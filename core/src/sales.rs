//! الفواتير، القبض، الإلغاء، المرتجعات، الزبائن.
use crate::db::R;
use crate::*;
use serde_json::Value;

/// المبلغ المسترد عن `part` من أصل `subtotal` بعد توزيع الخصم. مجموع المرتجعات الجزئية يساوي المدفوع تماماً.
pub fn share(total: i64, subtotal: i64, part: i64) -> i64 {
    if subtotal == 0 {
        0
    } else {
        (total as i128 * part as i128 / subtotal as i128) as i64
    }
}

fn method(p: &Value) -> &'static str {
    if text(p, "method") == "card" {
        "card"
    } else {
        "cash"
    }
}

impl App {
    pub(crate) fn sale_create(&self, u: &User, p: &Value) -> R<Value> {
        u.need("pos")?;
        let items = list(p, "items");
        if items.is_empty() {
            return Err("السلة فارغة".into());
        }
        let customer = num(p, "customer_id")?;
        if customer > 0 && self.db.int("SELECT COUNT(*) FROM customers WHERE id=? AND active=1", p![customer])? == 0 {
            return Err("الزبون غير موجود".into());
        }
        let inv = self.db.insert(
            &format!("INSERT INTO invoices(status,seller_id,customer_id,subtotal,total,note,created_at) VALUES('pending',?,?,0,0,?,{NOW})"),
            p![u.id, opt_id(customer), text(p, "note")],
        )?;
        let mut subtotal: i64 = 0;
        for it in items {
            let pr = self.product(num(it, "product_id")?)?;
            let pid = gi(&pr, "id");
            let name = gs(&pr, "name");
            let kind = gs(&pr, "kind");
            let asked = if has(it, "price") { Some(money(it, "price", "السعر")?) } else { None };
            let note = text(it, "note");
            let (qty, base, cost, serial_id, serial) = match kind.as_str() {
                "serial" => {
                    let s = self
                        .db
                        .one("SELECT * FROM serials WHERE id=? AND product_id=? AND status='in_stock'", p![num(it, "serial_id")?, pid])?
                        .ok_or_else(|| format!("اختر قطعة متوفرة من: {name}"))?;
                    let base = if s.get("price").map(|v| v.is_null()).unwrap_or(true) { gi(&pr, "price") } else { gi(&s, "price") };
                    (1, base, gi(&s, "cost"), gi(&s, "id"), gs(&s, "serial"))
                }
                "balance" => {
                    let amount = ranged(it, "amount", 1, MAX_MONEY, "مبلغ الرصيد")?;
                    if note.is_empty() {
                        return Err(format!("اكتب ملاحظة لبيع الرصيد: {name}"));
                    }
                    let m = gi(&pr, "markup");
                    let add = if gs(&pr, "markup_type") == "fixed" { m } else { (amount as i128 * m as i128 / 100) as i64 };
                    (1, amount + add, amount, 0, String::new())
                }
                _ => (ranged(it, "qty", 1, MAX_QTY, "الكمية")?, gi(&pr, "price"), gi(&pr, "cost"), 0, String::new()),
            };
            let price = asked.unwrap_or(base);
            if price != base && !u.can("discount") && !(kind == "balance" && price > base) {
                return Err(format!("ليست لديك صلاحية تغيير سعر: {name}"));
            }
            subtotal = price.checked_mul(qty).and_then(|x| x.checked_add(subtotal)).filter(|x| *x <= MAX_MONEY).ok_or("المبلغ كبير جداً")?;
            let item = self.db.insert(
                "INSERT INTO invoice_items(invoice_id,product_id,kind,name,serial_id,serial,qty,price,cost,note) VALUES(?,?,?,?,?,?,?,?,?,?)",
                p![inv, pid, kind.clone(), name.clone(), opt_id(serial_id), serial, qty, price, cost, note.clone()],
            )?;
            match kind.as_str() {
                "serial" => {
                    self.db.exec("UPDATE serials SET status='sold', item_id=? WHERE id=?", p![item, serial_id])?;
                    self.sync_serial(pid)?;
                    self.moved(pid, -1, "sale", inv, u.id, "")?;
                }
                "balance" => self
                    .wallet_add(u.id, pid, -cost, "sale", inv, &note, u.id)
                    .map_err(|_| format!("رصيدك من {name} لا يكفي"))?,
                _ => {
                    if self.db.exec("UPDATE products SET qty=qty-? WHERE id=? AND qty>=?", p![qty, pid, qty])? == 0 {
                        return Err(format!("الكمية المتوفرة من {name} هي {}", gi(&self.product(pid)?, "qty")));
                    }
                    self.moved(pid, -qty, "sale", inv, u.id, "")?;
                }
            }
        }
        let discount = ranged(p, "discount", 0, subtotal, "الخصم")?;
        if discount > 0 {
            u.need("discount")?;
        }
        self.db.exec(
            "UPDATE invoices SET subtotal=?,discount=?,total=? WHERE id=?",
            p![subtotal, discount, subtotal - discount, inv],
        )?;
        if flag(p, "pay") {
            self.pay(u, inv, p)?;
        }
        self.invoice_full(inv, u)
    }

    fn pay(&self, u: &User, id: i64, p: &Value) -> R<()> {
        u.need("cashier")?;
        let inv = self
            .db
            .one("SELECT * FROM invoices WHERE id=? AND status='pending'", p![id])?
            .ok_or("الفاتورة مدفوعة أو ملغاة")?;
        let m = method(p);
        let total = gi(&inv, "total");
        let received = if m == "cash" && has(p, "received") { money(p, "received", "المبلغ المستلم")? } else { total };
        if received < total {
            return Err("المبلغ المستلم أقل من الإجمالي".into());
        }
        let seen = gi(&inv, "seller_id") == u.id;
        self.db.exec(
            &format!("UPDATE invoices SET status='paid',cashier_id=?,method=?,received=?,seller_seen=?,paid_at={NOW} WHERE id=?"),
            p![u.id, m, received, seen, id],
        )?;
        Ok(())
    }

    pub(crate) fn sale_pay(&self, u: &User, p: &Value) -> R<Value> {
        let id = num(p, "id")?;
        self.pay(u, id, p)?;
        self.invoice_full(id, u)
    }

    pub(crate) fn sale_cancel(&self, u: &User, p: &Value) -> R<Value> {
        let id = num(p, "id")?;
        let inv = self
            .db
            .one("SELECT * FROM invoices WHERE id=? AND status='pending'", p![id])?
            .ok_or("لا يمكن إلغاء فاتورة مدفوعة. استخدم المرتجعات.")?;
        if gi(&inv, "seller_id") != u.id {
            u.need("cashier")?;
        }
        for it in self.db.rows("SELECT * FROM invoice_items WHERE invoice_id=?", p![id])? {
            self.put_back(u, &it, gi(&it, "qty"), "cancel", id, gi(&inv, "seller_id"))?;
        }
        self.db.exec("UPDATE invoices SET status='cancelled' WHERE id=?", p![id])?;
        Ok(Value::Null)
    }

    /// يعيد بضاعة سطر من فاتورة إلى مكانها (المخزن أو محفظة البائع)
    fn put_back(&self, u: &User, it: &Value, qty: i64, kind: &str, rf: i64, seller: i64) -> R<()> {
        let pid = gi(it, "product_id");
        match gs(it, "kind").as_str() {
            "serial" => {
                let n = self.db.exec(
                    "UPDATE serials SET status='in_stock', item_id=NULL WHERE id=? AND item_id=? AND status='sold'",
                    p![gi(it, "serial_id"), gi(it, "id")],
                )?;
                if n == 0 {
                    return Err(format!("القطعة {} عادت للمخزن بطريقة أخرى. اختر عدم الإرجاع للمخزن.", gs(it, "serial")));
                }
                self.sync_serial(pid)?;
                self.moved(pid, 1, kind, rf, u.id, "")
            }
            "balance" => self.wallet_add(seller, pid, gi(it, "cost"), kind, rf, "", u.id),
            _ => {
                self.db.exec("UPDATE products SET qty=qty+? WHERE id=?", p![qty, pid])?;
                self.moved(pid, qty, kind, rf, u.id, "")
            }
        }
    }

    // ---- عرض الفواتير ----
    fn invoice_full(&self, id: i64, u: &User) -> R<Value> {
        let mut inv = self
            .db
            .one(
                "SELECT i.*,s.name seller,k.name cashier,c.name customer,c.phone customer_phone,
                   (SELECT COALESCE(SUM(total),0) FROM returns r WHERE r.invoice_id=i.id) returned_total
                 FROM invoices i JOIN users s ON s.id=i.seller_id LEFT JOIN users k ON k.id=i.cashier_id
                 LEFT JOIN customers c ON c.id=i.customer_id WHERE i.id=?",
                p![id],
            )?
            .ok_or("الفاتورة غير موجودة")?;
        let mut items = self.db.rows("SELECT id,product_id,kind,name,serial,qty,price,cost,note,returned FROM invoice_items WHERE invoice_id=?", p![id])?;
        for r in items.iter_mut() {
            // مبلغ الرصيد المحول ليس سراً، أما كلفة البضاعة فلأصحاب الصلاحية
            let kind = gs(r, "kind");
            let cost = gi(r, "cost");
            if let Some(m) = r.as_object_mut() {
                if kind == "balance" {
                    m.insert("amount".into(), Value::from(cost));
                }
                if !u.can("cost") {
                    m.remove("cost");
                }
            }
        }
        if let Some(m) = inv.as_object_mut() {
            m.insert("items".into(), Value::from(items));
        }
        Ok(inv)
    }

    fn sees_all(u: &User) -> bool {
        u.can("cashier") || u.can("returns") || u.can("reports")
    }

    pub(crate) fn invoice(&self, u: &User, p: &Value) -> R<Value> {
        let inv = self.invoice_full(num(p, "id")?, u)?;
        if !Self::sees_all(u) && gi(&inv, "seller_id") != u.id {
            return Err("الفاتورة غير موجودة".into());
        }
        Ok(inv)
    }

    pub(crate) fn invoices(&self, u: &User, p: &Value) -> R<Value> {
        let own = if Self::sees_all(u) { 0 } else { u.id };
        let st = text(p, "status");
        let q = text(p, "q").replace(['%', '_'], "");
        let like = format!("%{q}%");
        let cust = num(p, "customer_id")?;
        let (from, to) = (text(p, "from"), text(p, "to"));
        Ok(Value::from(self.db.rows(
            "SELECT i.id,i.status,i.total,i.discount,i.method,i.created_at,i.paid_at,s.name seller,c.name customer,
               (SELECT COUNT(*) FROM invoice_items x WHERE x.invoice_id=i.id) lines,
               (SELECT COALESCE(SUM(total),0) FROM returns r WHERE r.invoice_id=i.id) returned_total
             FROM invoices i JOIN users s ON s.id=i.seller_id LEFT JOIN customers c ON c.id=i.customer_id
             WHERE (?=0 OR i.seller_id=?) AND (?='' OR i.status=?) AND (?=0 OR i.customer_id=?)
               AND (?='' OR date(i.created_at)>=?) AND (?='' OR date(i.created_at)<=?)
               AND (?='' OR CAST(i.id AS TEXT)=? OR c.name LIKE ? OR c.phone LIKE ?
                    OR EXISTS(SELECT 1 FROM invoice_items x WHERE x.invoice_id=i.id AND (x.serial LIKE ? OR x.name LIKE ?)))
             ORDER BY i.id DESC LIMIT 300",
            p![own, own, st.clone(), st, cust, cust, from.clone(), from, to.clone(), to, q.clone(), q, like.clone(), like.clone(), like.clone(), like],
        )?))
    }

    // ---- المرتجعات ----
    pub(crate) fn return_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("returns")?;
        let id = num(p, "invoice_id")?;
        let restock = flag(p, "restock");
        let inv = self
            .db
            .one("SELECT * FROM invoices WHERE id=? AND status='paid'", p![id])?
            .ok_or("الإرجاع للفواتير المدفوعة فقط")?;
        let (total, subtotal) = (gi(&inv, "total"), gi(&inv, "subtotal"));
        let ret = self.db.insert(
            &format!("INSERT INTO returns(invoice_id,user_id,total,method,restock,note,at) VALUES(?,?,0,?,?,?,{NOW})"),
            p![id, u.id, gs(&inv, "method"), restock, text(p, "note")],
        )?;
        let mut sum = 0;
        for r in list(p, "items") {
            let qty = ranged(r, "qty", 0, MAX_QTY, "الكمية")?;
            if qty == 0 {
                continue;
            }
            let it = self
                .db
                .one("SELECT * FROM invoice_items WHERE id=? AND invoice_id=?", p![num(r, "item_id")?, id])?
                .ok_or("المادة ليست في هذه الفاتورة")?;
            if gi(&it, "returned") + qty > gi(&it, "qty") {
                return Err(format!("الكمية المرتجعة أكبر من المباعة: {}", gs(&it, "name")));
            }
            let before = self.db.int("SELECT COALESCE(SUM(returned*price),0) FROM invoice_items WHERE invoice_id=?", p![id])?;
            let amount = share(total, subtotal, before + qty * gi(&it, "price")) - share(total, subtotal, before);
            self.db.exec("UPDATE invoice_items SET returned=returned+? WHERE id=?", p![qty, gi(&it, "id")])?;
            if restock {
                self.put_back(u, &it, qty, "return", ret, gi(&inv, "seller_id"))?;
            } else if gs(&it, "kind") == "serial" {
                self.db.exec(
                    "UPDATE serials SET status='damaged' WHERE id=? AND item_id=? AND status='sold'",
                    p![gi(&it, "serial_id"), gi(&it, "id")],
                )?;
            }
            let cost_back = if restock { qty * gi(&it, "cost") } else { 0 };
            self.db.exec(
                "INSERT INTO return_items(return_id,item_id,qty,amount,cost_back) VALUES(?,?,?,?,?)",
                p![ret, gi(&it, "id"), qty, amount, cost_back],
            )?;
            sum += amount;
        }
        if self.db.int("SELECT COUNT(*) FROM return_items WHERE return_id=?", p![ret])? == 0 {
            return Err("حدد المواد المرتجعة".into());
        }
        self.db.exec("UPDATE returns SET total=? WHERE id=?", p![sum, ret])?;
        Ok(obj! {"id" => ret, "total" => sum})
    }

    pub(crate) fn returns(&self, u: &User, _p: &Value) -> R<Value> {
        u.need("returns")?;
        Ok(Value::from(self.db.rows(
            "SELECT r.id,r.invoice_id,r.total,r.restock,r.note,r.at,u.name user,c.name customer,
               (SELECT group_concat(i.name||' × '||x.qty,'، ') FROM return_items x JOIN invoice_items i ON i.id=x.item_id WHERE x.return_id=r.id) items
             FROM returns r JOIN users u ON u.id=r.user_id JOIN invoices v ON v.id=r.invoice_id LEFT JOIN customers c ON c.id=v.customer_id
             ORDER BY r.id DESC LIMIT 200",
            p![],
        )?))
    }

    // ---- جرس البائع ----
    pub(crate) fn notices(&self, u: &User) -> R<Value> {
        let rows = self.db.rows(
            "SELECT i.id,i.total,i.paid_at,k.name cashier FROM invoices i LEFT JOIN users k ON k.id=i.cashier_id
             WHERE i.seller_id=? AND i.status='paid' AND i.seller_seen=0 ORDER BY i.paid_at DESC LIMIT 50",
            p![u.id],
        )?;
        let pending = if u.can("cashier") { self.db.int("SELECT COUNT(*) FROM invoices WHERE status='pending'", p![])? } else { 0 };
        Ok(obj! {"paid" => rows, "pending" => pending})
    }
    pub(crate) fn notices_seen(&self, u: &User) -> R<Value> {
        self.db.exec("UPDATE invoices SET seller_seen=1 WHERE seller_id=? AND status='paid'", p![u.id])?;
        Ok(Value::Null)
    }

    // ---- الزبائن ----
    pub(crate) fn customers(&self, u: &User, p: &Value) -> R<Value> {
        if !u.can("customers") {
            u.need("pos")?;
        }
        let q = text(p, "q").replace(['%', '_'], "");
        let like = format!("%{q}%");
        Ok(Value::from(self.db.rows(
            "SELECT c.id,c.name,c.phone,c.note,
               (SELECT COUNT(*) FROM invoices i WHERE i.customer_id=c.id AND i.status='paid') invoices,
               (SELECT COALESCE(SUM(total),0) FROM invoices i WHERE i.customer_id=c.id AND i.status='paid') sales,
               (SELECT COALESCE(SUM(r.total),0) FROM returns r JOIN invoices i ON i.id=r.invoice_id WHERE i.customer_id=c.id) returns
             FROM customers c WHERE c.active=1 AND (?='' OR c.name LIKE ? OR c.phone LIKE ?) ORDER BY c.name LIMIT 500",
            p![q, like.clone(), like],
        )?))
    }

    pub(crate) fn customer_save(&self, u: &User, p: &Value) -> R<Value> {
        let id = num(p, "id")?;
        if id > 0 || !u.can("pos") {
            u.need("customers")?;
        }
        if flag(p, "remove") {
            self.db.exec("UPDATE customers SET active=0 WHERE id=?", p![id])?;
            return Ok(Value::Null);
        }
        let name = need_text(p, "name", "اسم الزبون")?;
        let (phone, note) = (text(p, "phone"), text(p, "note"));
        if id > 0 {
            self.db.exec("UPDATE customers SET name=?,phone=?,note=? WHERE id=?", p![name, phone, note, id])?;
            Ok(Value::from(id))
        } else {
            Ok(Value::from(self.db.insert("INSERT INTO customers(name,phone,note) VALUES(?,?,?)", p![name, phone, note])?))
        }
    }
}
