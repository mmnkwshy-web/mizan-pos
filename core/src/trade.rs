//! البيع والإرجاع والشراء وسجلاتها.
use crate::db::R;
use crate::*;

impl App {
    pub(crate) fn sale_save(&self, u: &User, p: &Value) -> R<Value> {
        let items = list(p, "items");
        if items.is_empty() {
            return Err("الفاتورة فارغة. امسح مادة أو ابحث عنها أولاً.".into());
        }
        let (mut total, mut pieces) = (0i64, 0i64);
        for i in items {
            let q = ranged(i, "qty", 1, MAX_QTY, "العدد")?;
            total += q * ranged(i, "price", 0, MAX_MONEY / MAX_QTY * 1000, "السعر")?;
            pieces += q;
        }
        if total > MAX_MONEY {
            return Err("مجموع الفاتورة أكبر من الحد المسموح".into());
        }
        // total بعد الخصم هو المبلغ المعتمد في كل الحسابات
        let discount = ranged(p, "discount", 0, MAX_MONEY, "الخصم")?;
        if discount > total {
            return Err("الخصم أكبر من مجموع الفاتورة".into());
        }
        total -= discount;
        let (name, phone) = (text(p, "name"), clean(&text(p, "phone")));
        let paid = if flag(p, "debt") { ranged(p, "paid", 0, total, "المبلغ المدفوع")? } else { total };
        let debt = total - paid;
        if debt > 0 && name.is_empty() {
            return Err("اكتب اسم الزبون حتى يُسجل الدين عليه".into());
        }
        let customer = if name.is_empty() { Value::Null } else { self.customer(&name, &phone, debt > 0)? };
        let at = self.now()?;
        let id = self.db.insert(
            "INSERT INTO sales(at,user,customer_id,name,phone,total,paid,debt,pieces,discount) VALUES(?,?,?,?,?,?,?,?,?,?)",
            p![at, u.name.clone(), customer.clone(), name, phone, total, paid, debt, pieces, discount],
        )?;
        let oversell = self.setting("oversell")? == "1";
        for i in items {
            let (pid, q) = (num(i, "product_id")?, num(i, "qty")?);
            let r = self.db.one("SELECT name,COALESCE(barcode,'') barcode,cost,qty FROM products WHERE id=? AND active=1", p![pid])?.ok_or("إحدى المواد حُذفت من المخزن. أزلها من الفاتورة.")?;
            if gi(&r, "qty") < q && !oversell {
                return Err(format!("المتوفر من «{}» هو {} فقط", gs(&r, "name"), gi(&r, "qty").max(0)));
            }
            self.db.exec("UPDATE products SET qty=qty-? WHERE id=?", p![q, pid])?;
            self.db.exec(
                "INSERT INTO sale_items(sale_id,product_id,name,barcode,qty,price,cost) VALUES(?,?,?,?,?,?,?)",
                p![id, pid, gs(&r, "name"), gs(&r, "barcode"), q, num(i, "price")?, gi(&r, "cost")],
            )?;
        }
        if debt > 0 {
            self.ledger(u, customer.as_i64().unwrap_or(0), "sale", debt, id, "")?;
        }
        self.sale_row(id, u.admin)
    }

    fn sale_row(&self, id: i64, admin: bool) -> R<Value> {
        let mut s = self
            .db
            .one("SELECT s.*, COALESCE(c.balance,0) balance FROM sales s LEFT JOIN customers c ON c.id=s.customer_id WHERE s.id=?", p![id])?
            .ok_or("الفاتورة غير موجودة")?;
        let cost = if admin { ",cost" } else { "" };
        set(&mut s, "items", self.db.rows(&format!("SELECT id,product_id,name,barcode,qty,price,returned{cost} FROM sale_items WHERE sale_id=? ORDER BY id"), p![id])?);
        set(&mut s, "returns", self.db.rows("SELECT at,user,cash,debt FROM returns WHERE sale_id=? ORDER BY id", p![id])?);
        Ok(s)
    }

    pub(crate) fn sale(&self, u: &User, p: &Value) -> R<Value> {
        u.need("sales")?;
        self.sale_row(num(p, "id")?, u.admin)
    }

    pub(crate) fn sales(&self, u: &User, p: &Value) -> R<Value> {
        u.need("sales")?;
        let q = clean(&text(p, "q"));
        let mut args = vec![];
        let mut w = String::new();
        // رقم قصير = رقم فاتورة، وإلا فبحث في الاسم والهاتف داخل الفترة
        let number = q.parse::<i64>().ok().filter(|_| q.len() < 9 && !q.starts_with('0'));
        if let Some(n) = number {
            w.push_str(" AND s.id=?");
            args.push(n.into());
        } else {
            w.push_str(&period(p, "s.at", &mut args));
            if !q.is_empty() {
                w.push_str(" AND (s.phone LIKE ? OR s.customer_id IN (SELECT id FROM customers WHERE 1=1");
                args.push(format!("%{}%", q.replace(['%', '_'], "")).into());
                let c = words(&q, "norm", &mut args);
                w.push_str(&format!("{c}))"));
            }
        }
        let page = ranged(p, "page", 0, 1_000_000, "رقم الصفحة")?;
        let mut out = self
            .db
            .one(&format!("SELECT COUNT(*) count, COALESCE(SUM(s.total),0) total, COALESCE(SUM(s.debt),0) debt, COALESCE(SUM(s.discount),0) discount FROM sales s WHERE 1=1{w}"), &args)?
            .unwrap_or(obj! {});
        if q.is_empty() {
            // المقبوض فعلياً في الفترة: المدفوع عند البيع + تسديد الديون − المُرجع نقداً
            let sum = |sql: &str, col: &str| -> R<i64> {
                let mut a = vec![];
                let w = period(p, col, &mut a);
                self.db.int(&format!("{sql} WHERE 1=1{w}"), &a)
            };
            let paid = sum("SELECT COALESCE(SUM(paid),0) FROM sales", "at")?;
            let settled = sum("SELECT COALESCE(-SUM(CASE WHEN kind='pay' THEN amount ELSE 0 END),0) FROM ledger", "at")?;
            let back = sum("SELECT COALESCE(SUM(cash),0) FROM returns", "at")?;
            set(&mut out, "returned", sum("SELECT COALESCE(SUM(cash+debt),0) FROM returns", "at")?);
            set(&mut out, "settled", settled);
            set(&mut out, "cash", paid + settled - back);
            if u.admin {
                // الصافي بعد الخصم والمرتجع، ناقص كلفة ما بقي عند الزبائن
                let net = self.db.int(&format!("SELECT COALESCE(SUM(s.total-s.returned),0) FROM sales s WHERE 1=1{w}"), &args)?;
                let cost = self.db.int(&format!("SELECT COALESCE(SUM(i.cost*(i.qty-i.returned)),0) FROM sales s JOIN sale_items i ON i.sale_id=s.id WHERE 1=1{w}"), &args)?;
                let v = net - cost;
                set(&mut out, "profit", v);
            }
        }
        let rows = self.db.rows(
            &format!("SELECT s.id,s.at,s.user,s.name,s.phone,s.total,s.paid,s.debt,s.returned,s.pieces,s.discount FROM sales s WHERE 1=1{w} ORDER BY s.id DESC LIMIT {PAGE} OFFSET {}", page * PAGE),
            &args,
        )?;
        set(&mut out, "rows", rows);
        Ok(out)
    }

    /// إرجاع مواد من فاتورة: تعود للمخزن، ويُخصم المبلغ من دين الفاتورة أولاً ثم يُرد الباقي نقداً
    pub(crate) fn sale_return(&self, u: &User, p: &Value) -> R<Value> {
        u.need("sales")?;
        let id = num(p, "id")?;
        let s = self.sale_row(id, false)?;
        let (mut back, mut gross) = (0i64, 0i64);
        for r in list(&s, "items") {
            back += gi(r, "returned") * gi(r, "price");
            gross += gi(r, "qty") * gi(r, "price");
        }
        for i in list(p, "items") {
            let (item, q) = (num(i, "id")?, ranged(i, "qty", 0, MAX_QTY, "عدد المرتجع")?);
            if q == 0 {
                continue;
            }
            let r = list(&s, "items").iter().find(|r| gi(r, "id") == item).ok_or("المادة ليست في هذه الفاتورة")?;
            if self.db.exec("UPDATE sale_items SET returned=returned+? WHERE id=? AND qty-returned>=?", p![q, item, q])? == 0 {
                return Err(format!("العدد المرتجع من «{}» أكبر من المتبقي في الفاتورة", gs(r, "name")));
            }
            self.db.exec("UPDATE products SET qty=qty+? WHERE id=?", p![q, gi(r, "product_id")])?;
            back += q * gi(r, "price");
        }
        if list(p, "items").iter().all(|i| gi(i, "qty") == 0) {
            return Err("حدد عدد القطع المرتجعة".into());
        }
        // نصيب المرتجع من الخصم يُطرح منه، ومجموع المرتجعات لا يتجاوز ما دُفع فعلاً
        let amount = if gross == 0 { 0 } else { (gi(&s, "total") as i128 * back as i128 / gross as i128) as i64 - gi(&s, "returned") };
        let before = self.db.int("SELECT COALESCE(SUM(debt),0) FROM returns WHERE sale_id=?", p![id])?;
        let debt = amount.min(gi(&s, "debt") - before).min(gi(&s, "balance")).max(0);
        self.db.insert("INSERT INTO returns(at,sale_id,user,cash,debt) VALUES(?,?,?,?,?)", p![self.now()?, id, u.name.clone(), amount - debt, debt])?;
        self.db.exec("UPDATE sales SET returned=returned+? WHERE id=?", p![amount, id])?;
        if debt > 0 {
            self.ledger(u, gi(&s, "customer_id"), "return", -debt, id, "")?;
        }
        let mut out = self.sale_row(id, u.admin)?;
        set(&mut out, "back_cash", amount - debt);
        set(&mut out, "back_debt", debt);
        Ok(out)
    }

    // ---- الشراء ----
    /// product_id = 0 يعني مادة جديدة تُضاف إلى المخزن
    pub(crate) fn buy_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("buy")?;
        let items = list(p, "items");
        if items.is_empty() {
            return Err("قائمة الشراء فارغة".into());
        }
        let id = self.db.insert(
            "INSERT INTO buys(at,user,supplier,phone,notes,total,pieces) VALUES(?,?,?,?,?,0,0)",
            p![self.now()?, u.name.clone(), text(p, "supplier"), clean(&text(p, "phone")), text(p, "notes")],
        )?;
        let (mut total, mut pieces) = (0i64, 0i64);
        for i in items {
            let (q, cost, price) = (ranged(i, "qty", 1, MAX_QTY, "العدد")?, ranged(i, "cost", 0, MAX_MONEY / 1000, "سعر الشراء")?, ranged(i, "price", 0, MAX_MONEY / 1000, "سعر البيع")?);
            let mut pid = num(i, "product_id")?;
            if pid == 0 {
                pid = self.put_product(0, &need_text(i, "name", "اسم المادة الجديدة")?, &text(i, "barcode"), price, cost, q, 0)?.0;
            } else if self.db.exec("UPDATE products SET qty=qty+?, cost=?, price=? WHERE id=? AND active=1", p![q, cost, price, pid])? == 0 {
                return Err("إحدى المواد حُذفت من المخزن. أزلها من القائمة.".into());
            }
            self.db.exec("INSERT INTO buy_items(buy_id,product_id,name,barcode,qty,cost,price) SELECT ?,id,name,COALESCE(barcode,''),?,?,? FROM products WHERE id=?", p![id, q, cost, price, pid])?;
            total += q * cost;
            pieces += q;
        }
        if total > MAX_MONEY {
            return Err("مجموع القائمة أكبر من الحد المسموح".into());
        }
        self.db.exec("UPDATE buys SET total=?, pieces=? WHERE id=?", p![total, pieces, id])?;
        self.buy_row(id)
    }

    fn buy_row(&self, id: i64) -> R<Value> {
        let mut b = self.db.one("SELECT * FROM buys WHERE id=?", p![id])?.ok_or("القائمة غير موجودة")?;
        set(&mut b, "items", self.db.rows("SELECT * FROM buy_items WHERE buy_id=? ORDER BY id", p![id])?);
        Ok(b)
    }
    pub(crate) fn buy(&self, u: &User, p: &Value) -> R<Value> {
        u.need("buy")?;
        self.buy_row(num(p, "id")?)
    }

    pub(crate) fn buys(&self, u: &User, p: &Value) -> R<Value> {
        u.need("buy")?;
        let mut args = vec![];
        let mut w = period(p, "at", &mut args);
        let q = clean(&text(p, "q")).replace(['%', '_'], "");
        if !q.is_empty() {
            w.push_str(" AND (supplier LIKE ? OR phone LIKE ? OR CAST(id AS TEXT)=?)");
            args.extend([Value::from(format!("%{q}%")), Value::from(format!("%{q}%")), Value::from(q)]);
        }
        let page = ranged(p, "page", 0, 1_000_000, "رقم الصفحة")?;
        let mut out = self.db.one(&format!("SELECT COUNT(*) count, COALESCE(SUM(CASE WHEN cancelled=0 THEN total ELSE 0 END),0) total FROM buys WHERE 1=1{w}"), &args)?.unwrap_or(obj! {});
        set(&mut out, "rows", self.db.rows(&format!("SELECT * FROM buys WHERE 1=1{w} ORDER BY id DESC LIMIT {PAGE} OFFSET {}", page * PAGE), &args)?);
        Ok(out)
    }

    /// إلغاء قائمة شراء يسحب كمياتها من المخزن
    pub(crate) fn buy_cancel(&self, u: &User, p: &Value) -> R<Value> {
        u.need("buy")?;
        let id = num(p, "id")?;
        if self.db.exec("UPDATE buys SET cancelled=1 WHERE id=? AND cancelled=0", p![id])? == 0 {
            return Err("القائمة ملغاة مسبقاً أو غير موجودة".into());
        }
        for i in self.db.rows("SELECT product_id,name,qty FROM buy_items WHERE buy_id=?", p![id])? {
            if self.db.exec("UPDATE products SET qty=qty-? WHERE id=? AND qty>=?", p![gi(&i, "qty"), gi(&i, "product_id"), gi(&i, "qty")])? == 0 {
                return Err(format!("لا يمكن الإلغاء: بيع جزء من «{}» والمتبقي أقل من كمية الشراء", gs(&i, "name")));
            }
        }
        self.buy_row(id)
    }
}
