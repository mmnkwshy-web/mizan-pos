//! نقطة البيع، الكاشير، الفواتير، المرتجعات، الجرس.
use crate::*;

impl App {
    /// رقم تسلسلي يومي: INV-261226-0001
    fn next_number(&self) -> R<String> {
        let pre = format!("INV-{}-", self.scalar("strftime('%Y%m%d','now','localtime')")?.get(2..).unwrap_or(""));
        let n = self.db.int("SELECT COALESCE(MAX(CAST(substr(number,12) AS INTEGER)),0) FROM invoices WHERE number LIKE ?", p![format!("{pre}%")])?;
        Ok(format!("{pre}{:04}", n + 1))
    }

    /// طلب أُعيد إرساله بعد انقطاع الشبكة يعيد نفس الفاتورة بدل تكرارها
    fn repeated(&self, u: &User, p: &Value) -> R<Option<Value>> {
        let rid = text(p, "rid");
        if rid.is_empty() {
            return Ok(None);
        }
        self.db.one("SELECT id,number FROM invoices WHERE rid=? AND user_id=?", p![rid, u.id])
    }
    fn rid(p: &Value) -> Value {
        match text(p, "rid") {
            s if s.is_empty() => Value::Null,
            s => Value::from(s),
        }
    }

    pub(crate) fn pos(&self, u: &User, p: &Value) -> R<Value> {
        let lines = flag(p, "lines");
        u.need(&[if lines { "lines_pos" } else { "sell" }])?;
        let own = u.dept_sql("p.department_id");
        let mut products = self.db.rows(
            &format!(
                "SELECT p.id,COALESCE(p.barcode,'') barcode,p.name,p.sell,p.cur,p.stock-p.reserved free,p.img,p.department_id dept,d.name department FROM products p
                 JOIN departments d ON d.id=p.department_id WHERE p.active=1 AND p.is_balance=0 AND d.is_lines=? AND p.stock>p.reserved{own} ORDER BY p.id DESC"
            ),
            p![lines],
        )?;
        let mut tiers: HashMap<i64, Vec<Value>> = HashMap::new();
        for r in self.db.rows("SELECT product_id,label,price FROM product_prices ORDER BY id", p![])? {
            tiers.entry(gi(&r, "product_id")).or_default().push(obj! {"label" => gs(&r, "label"), "price" => gi(&r, "price")});
        }
        for r in products.iter_mut() {
            if let Some(t) = tiers.remove(&gi(r, "id")) {
                set(r, "prices", t);
            }
        }
        let mut out = obj! {
            "products" => products,
            "departments" => self.db.rows(&format!("SELECT id,name FROM departments d WHERE is_lines=?{} ORDER BY name", u.dept_sql("d.id")), p![lines])?,
            "customers" => self.db.rows("SELECT customer name,phone,MAX(location) location FROM invoices WHERE customer<>'زبون نقدي' GROUP BY lower(customer),phone ORDER BY MAX(id) DESC LIMIT 2000", p![])?,
        };
        if lines {
            set(&mut out, "serials", self.db.rows(
                &format!("SELECT s.serial,s.product_id FROM serials s JOIN products p ON p.id=s.product_id WHERE s.status='in_stock' AND p.active=1{own} ORDER BY s.id"), p![])?);
        } else {
            set(&mut out, "cards", self.db.rows(
                "SELECT p.id,p.name,p.cur,p.markup_type,p.markup,w.balance FROM wallets w JOIN products p ON p.id=w.product_id WHERE w.user_id=? AND p.active=1 ORDER BY p.name", p![u.id])?);
        }
        Ok(out)
    }

    pub(crate) fn checkout(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["sell", "lines_pos"])?;
        if let Some(r) = self.repeated(u, p)? {
            return Ok(r);
        }
        let items = list(p, "items");
        if items.is_empty() || items.len() > 300 {
            return Err("السلة فارغة أو الكمية غير متوفرة.".into());
        }
        let method = match text(p, "method").as_str() {
            "delivery" => "delivery",
            "credit" => "credit",
            _ => "cash",
        };
        let customer = match text(p, "customer") {
            s if s.is_empty() => "زبون نقدي".to_string(),
            s => s.chars().take(80).collect(),
        };
        if method == "credit" && customer == "زبون نقدي" {
            return Err("اكتب اسم الزبون قبل البيع بالدين (آجل).".into());
        }
        let (loc, fee) = if method == "delivery" { (text(p, "location"), money(p, "delivery", "أجور التوصيل")?) } else { (String::new(), 0) };
        let number = self.next_number()?;
        let inv = self.db.insert(
            &format!("INSERT INTO invoices(number,rid,customer,phone,location,method,delivery,notes,user_id,seller,at,day) VALUES(?,?,?,?,?,?,?,?,?,?,{NOW},{TODAY})"),
            p![number.clone(), Self::rid(p), customer, clean(&text(p, "phone")), loc, method, fee, text(p, "notes"), u.id, u.name.clone()],
        )?;
        for it in items {
            let pr = self.product(num(it, "id")?)?;
            let (id, name) = (gi(&pr, "id"), gs(&pr, "name"));
            let lines = gi(&pr, "is_lines") == 1;
            u.need(&[if lines { "lines_pos" } else { "sell" }])?;
            if gi(&pr, "is_balance") == 1 || !u.sees(gi(&pr, "department_id")) {
                return Err(format!("({name}) غير متاحة للبيع هنا."));
            }
            let qty = if lines { 1 } else { ranged(it, "qty", 1, MAX_QTY, "الكمية")? };
            // السعر المختار يجب أن يكون أحد أسعار المادة، والتعديل تخفيض فقط
            let list_p = if has(it, "list") { money(it, "list", "السعر")? } else { gi(&pr, "sell") };
            if list_p != gi(&pr, "sell") && self.db.int("SELECT COUNT(*) FROM product_prices WHERE product_id=? AND price=?", p![id, list_p])? == 0 {
                return Err(format!("تغير سعر ({name}). حدّث الصفحة وأضفها من جديد."));
            }
            let price = if has(it, "price") { money(it, "price", "السعر")? } else { list_p };
            if price > list_p {
                return Err("لا يمكن رفع السعر. يمكنك التخفيض فقط.".into());
            }
            if self.db.exec("UPDATE products SET reserved=reserved+? WHERE id=? AND stock-reserved>=?", p![qty, id, qty])? == 0 {
                return Err(format!("الكمية المتاحة من ({name}) هي {} فقط.", gi(&pr, "stock") - gi(&pr, "reserved")));
            }
            let serial = if lines { clean(&text(it, "serial")) } else { String::new() };
            let sale = self.db.insert(
                "INSERT INTO sales(invoice_id,product_id,name,qty,price,list,cost,cur,serial) VALUES(?,?,?,?,?,?,?,?,?)",
                p![inv, id, name.clone(), qty, price, list_p, gi(&pr, "buy"), gs(&pr, "cur"), serial.clone()],
            )?;
            if lines && self.db.exec("UPDATE serials SET status='reserved',sale_id=? WHERE serial=? AND product_id=? AND status='in_stock'", p![sale, serial.clone(), id])? == 0 {
                return Err(format!("السيريال {serial} غير متوفر. اختر غيره."));
            }
        }
        self.recalc(inv)?;
        Ok(obj! {"id" => inv, "number" => number})
    }

    pub(crate) fn sell_balance(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["sell"])?;
        if let Some(r) = self.repeated(u, p)? {
            return Ok(r);
        }
        let note = need_text(p, "note", "ملاحظة لعملية بيع الرصيد")?;
        let c = self.product(num(p, "id")?)?;
        if gi(&c, "is_balance") != 1 {
            return Err("بطاقة الرصيد غير موجودة.".into());
        }
        let face = ranged(p, "amount", 1, MAX_MONEY, "المبلغ")?;
        let m = gi(&c, "markup") as i128;
        let profit = if gs(&c, "markup_type") == "fixed" { m } else { (face as i128 * m + 5000) / 10_000 } as i64;
        let customer = match text(p, "customer") {
            s if s.is_empty() => "زبون نقدي".to_string(),
            s => s,
        };
        let number = self.next_number()?;
        let inv = self.db.insert(
            &format!("INSERT INTO invoices(number,rid,customer,phone,notes,user_id,seller,at,day) VALUES(?,?,?,?,?,?,?,{NOW},{TODAY})"),
            p![number.clone(), Self::rid(p), customer, clean(&text(p, "phone")), format!("💳 بيع رصيد — {note}"), u.id, u.name.clone()],
        )?;
        let price = face + profit;
        self.db.exec(
            "INSERT INTO sales(invoice_id,product_id,name,qty,price,list,cost,cur,face) VALUES(?,?,?,1,?,?,?,?,?)",
            p![inv, gi(&c, "id"), gs(&c, "name"), price, price, face, gs(&c, "cur"), face],
        )?;
        self.balance_move(gi(&c, "id"), u.id, 0, -face, "sale", Value::from(inv), &note, &u.name)
            .map_err(|_| "المبلغ أكبر من رصيدك الحالي في هذه البطاقة.".to_string())?;
        self.recalc(inv)?;
        Ok(obj! {"id" => inv, "number" => number, "price" => price, "cur" => gs(&c, "cur")})
    }

    fn recalc(&self, inv: i64) -> R<()> {
        self.db.exec(
            "UPDATE invoices SET main=delivery+(SELECT COALESCE(SUM(qty*price),0) FROM sales WHERE invoice_id=invoices.id AND cur='main'),
               usd=(SELECT COALESCE(SUM(qty*price),0) FROM sales WHERE invoice_id=invoices.id AND cur='usd') WHERE id=?",
            p![inv],
        )?;
        Ok(())
    }

    fn items(&self, inv: i64) -> R<Vec<Value>> {
        self.db.rows("SELECT id,product_id,name,qty,returned,price,list,cur,face,serial FROM sales WHERE invoice_id=? ORDER BY id", p![inv])
    }

    pub(crate) fn invoice(&self, u: &User, p: &Value) -> R<Value> {
        let mut v = self.db.one("SELECT * FROM invoices WHERE id=?", p![num(p, "id")?])?.ok_or("الفاتورة غير موجودة")?;
        if gi(&v, "user_id") != u.id {
            u.need(&["cashier", "cashier_log", "customers", "return", "debts", "lines_stock"])?;
        }
        let id = gi(&v, "id");
        set(&mut v, "items", self.items(id)?);
        set(&mut v, "history", self.db.rows("SELECT name,qty,amount,cur,reason,user,at FROM returns WHERE invoice_id=? ORDER BY id", p![id])?);
        set(&mut v, "refunds", self.db.rows("SELECT cur,SUM(amount) amount FROM returns WHERE invoice_id=? GROUP BY cur", p![id])?);
        Ok(v)
    }

    // ---- الكاشير ----
    pub(crate) fn pending(&self, u: &User) -> R<Value> {
        u.need(&["cashier"])?;
        let mut rows = self.db.rows("SELECT * FROM invoices WHERE status='pending' ORDER BY id", p![])?;
        for r in rows.iter_mut() {
            let i = self.items(gi(r, "id"))?;
            set(r, "items", i);
        }
        Ok(Value::from(rows))
    }

    fn pending_one(&self, id: i64) -> R<Value> {
        self.db.one("SELECT * FROM invoices WHERE id=? AND status='pending'", p![id])?.ok_or_else(|| "هذه الفاتورة تمت محاسبتها أو إلغاؤها مسبقاً.".to_string())
    }

    pub(crate) fn confirm(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["cashier"])?;
        let id = num(p, "id")?;
        let inv = self.pending_one(id)?;
        // يمنع محاسبة مبلغ مختلف عما ظهر على شاشة الكاشير (إن عُدلت الفاتورة من جهاز آخر)
        if has(p, "main") && (num(p, "main")? != gi(&inv, "main") || num(p, "usd")? != gi(&inv, "usd")) {
            return Err("تغيرت الفاتورة من جهاز آخر. راجع المبلغ الجديد ثم أكّد.".into());
        }
        let items = self.items(id)?;
        for it in items.iter().filter(|i| gi(i, "face") == 0) {
            self.db.exec("UPDATE products SET stock=stock-?, reserved=reserved-? WHERE id=?", p![gi(it, "qty"), gi(it, "qty"), gi(it, "product_id")])?;
            if !gs(it, "serial").is_empty() {
                self.db.exec("UPDATE serials SET status='sold' WHERE sale_id=? AND status='reserved'", p![gi(it, "id")])?;
            }
        }
        let debt = gs(&inv, "method") == "credit";
        if debt {
            let mut rows: Vec<(String, i64, i64, String)> =
                items.iter().map(|i| (gs(i, "name"), gi(i, "qty"), gi(i, "price"), gs(i, "cur"))).collect();
            if gi(&inv, "delivery") > 0 {
                rows.push(("أجور التوصيل".into(), 1, gi(&inv, "delivery"), "main".into()));
            }
            for (name, qty, price, c) in rows {
                self.db.exec(
                    &format!("INSERT INTO debts(person,phone,invoice_id,number,name,qty,price,total,cur,at,user) VALUES(?,?,?,?,?,?,?,?,?,{NOW},?)"),
                    p![gs(&inv, "customer"), gs(&inv, "phone"), id, gs(&inv, "number"), name, qty, price, qty * price, c, u.name.clone()],
                )?;
            }
        }
        let received = if debt { Value::Null } else { opt_money(p, "received", "المبلغ المستلم")? };
        self.db.exec(
            &format!("UPDATE invoices SET status=?,cashier_id=?,cashier=?,paid_at={NOW},received=?,seen=? WHERE id=?"),
            p![if debt { "debt" } else { "paid" }, u.id, u.name.clone(), received, gi(&inv, "user_id") == u.id, id],
        )?;
        self.invoice(u, p)
    }

    pub(crate) fn cancel(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["cashier"])?;
        let id = num(p, "id")?;
        let inv = self.pending_one(id)?;
        for it in self.items(id)? {
            if gi(&it, "face") > 0 {
                let note = format!("إلغاء الفاتورة {}", gs(&inv, "number"));
                self.balance_move(gi(&it, "product_id"), gi(&inv, "user_id"), 0, gi(&it, "face"), "sale_cancel", Value::from(id), &note, &u.name)?;
            } else {
                self.release(&it, gi(&it, "qty"))?;
            }
        }
        self.db.exec("UPDATE invoices SET status='cancelled',cashier_id=?,cashier=?,paid_at=datetime('now','localtime'),seen=? WHERE id=?", p![u.id, u.name.clone(), gi(&inv, "user_id") == u.id, id])?;
        Ok(Value::Null)
    }

    fn release(&self, it: &Value, qty: i64) -> R<()> {
        self.db.exec("UPDATE products SET reserved=reserved-? WHERE id=?", p![qty, gi(it, "product_id")])?;
        self.db.exec("UPDATE serials SET status='in_stock',sale_id=NULL WHERE sale_id=? AND status='reserved'", p![gi(it, "id")])?;
        Ok(())
    }

    pub(crate) fn item_remove(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["cashier"])?;
        let it = self.db.one("SELECT * FROM sales WHERE id=?", p![num(p, "id")?])?.ok_or("المادة غير موجودة")?;
        let inv = gi(&it, "invoice_id");
        self.pending_one(inv)?;
        if gi(&it, "face") > 0 {
            return Err("بنود بيع الرصيد لا تُحذف من هنا. ألغِ الطلب بالكامل بدلاً من ذلك.".into());
        }
        let qty = ranged(p, "qty", 1, gi(&it, "qty"), "الكمية المحذوفة")?;
        let all = qty == gi(&it, "qty");
        if all && self.db.int("SELECT COUNT(*) FROM sales WHERE invoice_id=?", p![inv])? <= 1 {
            return Err("هذه آخر مادة في الفاتورة. استخدم «إلغاء الطلب» بدلاً من حذفها.".into());
        }
        self.release(&it, qty)?;
        if all {
            self.db.exec("DELETE FROM sales WHERE id=?", p![gi(&it, "id")])?;
        } else {
            self.db.exec("UPDATE sales SET qty=qty-? WHERE id=?", p![qty, gi(&it, "id")])?;
        }
        self.recalc(inv)?;
        self.db.exec(
            &format!("UPDATE invoices SET edit_log=edit_log||{NOW}||? WHERE id=?"),
            p![format!(" — حذف {qty} × {} (بواسطة {})\n", gs(&it, "name"), u.name), inv],
        )?;
        Ok(Value::Null)
    }

    pub(crate) fn cashier_note(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["cashier"])?;
        let id = num(p, "id")?;
        self.pending_one(id)?;
        self.db.exec("UPDATE invoices SET cashier_note=? WHERE id=?", p![text(p, "note"), id])?;
        Ok(Value::Null)
    }

    // ---- المرتجعات ----
    pub(crate) fn returnable(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["return"])?;
        let (q, lk) = like(p, "q");
        Ok(Value::from(self.db.rows(
            "SELECT s.id,s.name,s.serial,s.qty,s.returned,s.price,s.cur,i.number,i.customer,i.at,i.id invoice_id FROM sales s JOIN invoices i ON i.id=s.invoice_id
             WHERE i.status='paid' AND s.face=0 AND s.qty>s.returned AND (?='' OR i.number LIKE ? OR i.customer LIKE ? OR i.phone LIKE ? OR s.name LIKE ? OR s.serial LIKE ?)
             ORDER BY s.id DESC LIMIT 100",
            p![q, lk.clone(), lk.clone(), lk.clone(), lk.clone(), lk],
        )?))
    }

    /// يرجع كمية من بند واحد. يعيد (المبلغ، العملة)
    fn return_one(&self, u: &User, sale: i64, qty: i64, reason: &str) -> R<(i64, String)> {
        let s = self
            .db
            .one("SELECT s.*,i.status FROM sales s JOIN invoices i ON i.id=s.invoice_id WHERE s.id=? AND i.status='paid'", p![sale])?
            .ok_or("الإرجاع للفواتير المدفوعة فقط.")?;
        if gi(&s, "face") > 0 {
            return Err("مبيعات بطاقات الرصيد لا تُرجَع من هذه الصفحة. راجع مدير الأرصدة.".into());
        }
        if qty < 1 || qty > gi(&s, "qty") - gi(&s, "returned") {
            return Err("الكمية المطلوب إرجاعها غير صالحة أو تم إرجاعها مسبقاً.".into());
        }
        let id = gi(&s, "id");
        self.db.exec("UPDATE sales SET returned=returned+? WHERE id=?", p![qty, id])?;
        self.db.exec("UPDATE products SET stock=stock+? WHERE id=?", p![qty, gi(&s, "product_id")])?;
        self.db.exec("UPDATE serials SET status='in_stock',sale_id=NULL WHERE sale_id=? AND status='sold'", p![id])?;
        // مادة حُذفت من النظام بعد بيعها تعود للظهور عند إرجاعها
        self.db.exec("UPDATE products SET active=1 WHERE id=?", p![gi(&s, "product_id")])?;
        let amount = qty * gi(&s, "price");
        self.db.exec(
            &format!("INSERT INTO returns(sale_id,invoice_id,name,qty,amount,cur,reason,user_id,user,at) VALUES(?,?,?,?,?,?,?,?,?,{NOW})"),
            p![id, gi(&s, "invoice_id"), gs(&s, "name"), qty, amount, gs(&s, "cur"), reason, u.id, u.name.clone()],
        )?;
        Ok((amount, gs(&s, "cur")))
    }

    pub(crate) fn return_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["return"])?;
        let (amount, c) = self.return_one(u, num(p, "sale_id")?, num(p, "qty")?, &text(p, "reason"))?;
        Ok(obj! {"amount" => amount, "cur" => c})
    }

    /// إرجاع مواد محددة من الفاتورة أو كل المتبقي فيها دفعة واحدة
    pub(crate) fn invoice_return(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["return"])?;
        let id = num(p, "id")?;
        let left = self.db.rows("SELECT id,qty-returned n FROM sales WHERE invoice_id=? AND face=0 AND qty>returned", p![id])?;
        let mut want: Vec<(i64, i64)> = Vec::new();
        if flag(p, "full") {
            want = left.iter().map(|r| (gi(r, "id"), gi(r, "n"))).collect();
        } else {
            for i in list(p, "items") {
                let sale = num(i, "sale_id")?;
                if !left.iter().any(|r| gi(r, "id") == sale) {
                    return Err("توجد مادة لا يمكن إرجاعها من هذه الفاتورة أو أُرجعت مسبقاً.".into());
                }
                want.push((sale, num(i, "qty")?));
            }
        }
        if want.is_empty() {
            return Err("لا توجد مواد لإرجاعها.".into());
        }
        let (mut total, mut pieces) = (Two::default(), 0);
        let reason = text(p, "reason");
        for (sale, qty) in want {
            let (amount, c) = self.return_one(u, sale, qty, &reason)?;
            total.add(&c, amount);
            pieces += qty;
        }
        Ok(obj! {"pieces" => pieces, "main" => total.main, "usd" => total.usd})
    }

    pub(crate) fn returns(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["return"])?;
        let (q, lk) = like(p, "q");
        Ok(Value::from(self.db.rows(
            "SELECT r.*,i.number,i.customer FROM returns r JOIN invoices i ON i.id=r.invoice_id
             WHERE ?='' OR i.number LIKE ? OR i.customer LIKE ? OR r.name LIKE ? OR r.reason LIKE ? ORDER BY r.id DESC LIMIT 100",
            p![q, lk.clone(), lk.clone(), lk.clone(), lk],
        )?))
    }

    // ---- الجرس والتحديث الحي ----
    pub(crate) fn pulse(&self, u: &User) -> R<Value> {
        let inc = self.db.one(
            &format!("SELECT COUNT(*) count,COALESCE(SUM(main),0) main,COALESCE(SUM(usd),0) usd FROM invoices WHERE user_id=? AND status='paid' AND day={TODAY}"),
            p![u.id],
        )?;
        let pending = if u.can("cashier") { self.db.int("SELECT COUNT(*) FROM invoices WHERE status='pending'", p![])? } else { 0 };
        Ok(obj! {
            "rev" => format!("{}{}", self.boot_id, self.db.int("SELECT total_changes()", p![])?),
            "unread" => self.db.int("SELECT COUNT(*) FROM invoices WHERE user_id=? AND seen=0", p![u.id])?,
            "mine" => self.db.int("SELECT COUNT(*) FROM invoices WHERE user_id=? AND status='pending'", p![u.id])?,
            "pending" => pending,
            "income" => inc.unwrap_or(Value::Null),
        })
    }
    pub(crate) fn bell(&self, u: &User) -> R<Value> {
        Ok(Value::from(self.db.rows(
            &format!("SELECT id,number,customer,main,usd,cashier,paid_at,status,1-seen unread FROM invoices WHERE user_id=? AND status<>'pending' AND (seen=0 OR day={TODAY}) ORDER BY paid_at DESC LIMIT 20"),
            p![u.id],
        )?))
    }
    pub(crate) fn bell_read(&self, u: &User) -> R<Value> {
        self.db.exec("UPDATE invoices SET seen=1 WHERE user_id=? AND seen=0", p![u.id])?;
        Ok(Value::Null)
    }
}
