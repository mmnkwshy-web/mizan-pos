//! ورديات الكاشير، الزبائن، المديونون، المشتريات، سجل البيع.
use crate::*;

/// تاريخ من الواجهة: all أو YYYY-MM-DD، والافتراضي اليوم
fn day_filter(p: &Value, today: &str) -> String {
    let d = text(p, "date");
    if d == "all" || (d.len() == 10 && d.chars().all(|c| c.is_ascii_digit() || c == '-')) {
        d
    } else {
        today.to_string()
    }
}
/// متوسط كلفة القطعة بعد إضافة كمية بسعر جديد
fn average(pr: &Value, qty: i64, cost: i64) -> i64 {
    let (stock, buy) = (gi(pr, "stock") as i128, gi(pr, "buy") as i128);
    if stock <= 0 || buy <= 0 {
        return cost;
    }
    let n = stock + qty as i128;
    ((stock * buy + qty as i128 * cost as i128 + n / 2) / n) as i64
}
fn valid_day(d: &str) -> bool {
    d.len() == 10 && d.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() })
}
fn seller_name(p: &Value) -> String {
    match text(p, "seller") {
        s if s.is_empty() => "بائع".to_string(),
        s => s,
    }
}
fn person_sql() -> &'static str {
    "lower(trim(person))=lower(trim(?)) AND phone=?"
}

impl App {
    // ---- الورديات ----
    /// حركات كاشير في وردية: 0 = المفتوحة. الوارد ما قبضه، والصادر ما دفعه من الصندوق.
    fn shift_data(&self, cashier: i64, shift: i64) -> R<Value> {
        let w = if shift > 0 { format!("shift_id={shift}") } else { format!("shift_id IS NULL AND {{}}={cashier}") };
        let q = |sql: &str, who: &str| self.db.rows(&format!("{sql} AND {} ORDER BY x.id DESC", w.replace("{}", who)), p![]);
        let invoices = q("SELECT x.id,x.number,x.customer,x.seller,x.main,x.usd,x.paid_at at FROM invoices x WHERE x.status='paid'", "x.cashier_id")?;
        let returns = q("SELECT x.id,(SELECT number FROM invoices i WHERE i.id=x.invoice_id) number,(SELECT customer FROM invoices i WHERE i.id=x.invoice_id) customer,x.name,x.qty,x.amount,x.cur,x.at FROM returns x WHERE 1=1", "x.user_id")?;
        let purchases = q("SELECT x.id,x.number,x.seller,x.main,x.usd,x.at FROM purchases x WHERE x.drawer=1 AND x.status='active'", "x.user_id")?;
        let debts = q("SELECT x.id,x.person,x.amount,x.cur,x.note,x.at FROM debt_payments x WHERE x.drawer=1", "x.user_id")?;
        let (mut i, mut o) = (Two::default(), Two::default());
        for r in &invoices {
            i.add("main", gi(r, "main"));
            i.add("usd", gi(r, "usd"));
        }
        for r in &debts {
            i.add(&gs(r, "cur"), gi(r, "amount"));
        }
        for r in &returns {
            o.add(&gs(r, "cur"), gi(r, "amount"));
        }
        for r in &purchases {
            o.add("main", gi(r, "main"));
            o.add("usd", gi(r, "usd"));
        }
        let mut opened = self.db.one("SELECT closed_at t FROM shifts WHERE cashier_id=? ORDER BY id DESC LIMIT 1", p![cashier])?.map(|r| gs(&r, "t")).unwrap_or_default();
        if opened.is_empty() {
            opened = [&invoices, &returns, &purchases, &debts].iter().filter_map(|v| v.last().map(|r| gs(r, "at"))).min().unwrap_or(self.scalar(NOW)?);
        }
        Ok(obj! {"cashier_id" => cashier, "opened_at" => opened, "count" => invoices.len() + returns.len() + purchases.len() + debts.len(),
            "invoices" => invoices, "returns" => returns, "purchases" => purchases, "debts" => debts, "in" => i.json(), "out" => o.json()})
    }

    pub(crate) fn shift_open(&self, u: &User) -> R<Value> {
        u.need(&["cashier"])?;
        self.shift_data(u.id, 0)
    }

    pub(crate) fn shift_close(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["cashier"])?;
        let d = self.shift_data(u.id, 0)?;
        if gi(&d, "count") == 0 {
            return Err("لا توجد عمليات في ورديتك الحالية لتصفيرها.".into());
        }
        let (i, o) = (d.get("in").cloned().unwrap_or(Value::Null), d.get("out").cloned().unwrap_or(Value::Null));
        let n = |k: &str| list(&d, k).len();
        let id = self.db.insert(
            &format!("INSERT INTO shifts(cashier_id,cashier,opened_at,closed_at,invoices,in_main,in_usd,out_main,out_usd,outs,counted_main,counted_usd,note) VALUES(?,?,?,{NOW},?,?,?,?,?,?,?,?,?)"),
            p![u.id, u.name.clone(), gs(&d, "opened_at"), n("invoices"), gi(&i, "main"), gi(&i, "usd"), gi(&o, "main"), gi(&o, "usd"),
               n("returns") + n("purchases"), opt_money(p, "counted_main", "النقد الفعلي")?, opt_money(p, "counted_usd", "النقد الفعلي")?, text(p, "note")],
        )?;
        self.db.exec("UPDATE invoices SET shift_id=? WHERE shift_id IS NULL AND status='paid' AND cashier_id=?", p![id, u.id])?;
        self.db.exec("UPDATE returns SET shift_id=? WHERE shift_id IS NULL AND user_id=?", p![id, u.id])?;
        self.db.exec("UPDATE purchases SET shift_id=? WHERE shift_id IS NULL AND drawer=1 AND status='active' AND user_id=?", p![id, u.id])?;
        self.db.exec("UPDATE debt_payments SET shift_id=? WHERE shift_id IS NULL AND drawer=1 AND user_id=?", p![id, u.id])?;
        Ok(Value::from(id))
    }

    pub(crate) fn shifts(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["cashier_log"])?;
        let who = if u.admin { num(p, "cashier")? } else { u.id };
        let mut open = Vec::new();
        for r in self.db.rows(
            "SELECT id,name FROM users WHERE id IN (SELECT cashier_id FROM invoices WHERE status='paid' AND shift_id IS NULL UNION SELECT user_id FROM returns WHERE shift_id IS NULL
               UNION SELECT user_id FROM purchases WHERE drawer=1 AND status='active' AND shift_id IS NULL UNION SELECT user_id FROM debt_payments WHERE drawer=1 AND shift_id IS NULL) AND (?=0 OR id=?) ORDER BY name",
            p![who, who],
        )? {
            let mut d = self.shift_data(gi(&r, "id"), 0)?;
            let n = list(&d, "invoices").len();
            for k in ["invoices", "returns", "purchases", "debts"] {
                set(&mut d, k, Value::Null);
            }
            set(&mut d, "invoices", n);
            set(&mut d, "cashier", gs(&r, "name"));
            open.push(d);
        }
        Ok(obj! {
            "open" => open,
            "rows" => self.db.rows("SELECT * FROM shifts WHERE ?=0 OR cashier_id=? ORDER BY id DESC LIMIT 300", p![who, who])?,
            "cashiers" => if u.admin { self.db.rows("SELECT cashier_id id,MAX(cashier) name FROM shifts GROUP BY cashier_id ORDER BY 2", p![])? } else { vec![] },
        })
    }

    pub(crate) fn shift(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["cashier", "cashier_log"])?;
        let s = self.db.one("SELECT * FROM shifts WHERE id=?", p![num(p, "id")?])?.ok_or("الوردية غير موجودة.")?;
        if !u.admin && gi(&s, "cashier_id") != u.id {
            return Err("الوردية غير موجودة.".into());
        }
        let mut d = self.shift_data(gi(&s, "cashier_id"), gi(&s, "id"))?;
        set(&mut d, "shift", s);
        Ok(d)
    }

    // ---- الزبائن ----
    pub(crate) fn customers(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["customers"])?;
        let d = day_filter(p, &self.scalar(TODAY)?);
        let dd = p![d.clone(), d.clone()].to_vec();
        let mut rows = self.db.rows(
            "SELECT lower(trim(customer)) k,phone,MAX(customer) name,COUNT(*) invoices,SUM(main) main,SUM(usd) usd,group_concat(number,' ') numbers FROM invoices WHERE status='paid' AND (?='all' OR day=?) GROUP BY 1,2",
            &dd,
        )?;
        let refunds = self.db.rows(
            "SELECT lower(trim(i.customer)) k,i.phone,MAX(i.customer) name,COUNT(*) n,SUM(r.qty) qty,SUM(CASE r.cur WHEN 'usd' THEN 0 ELSE r.amount END) main,SUM(CASE r.cur WHEN 'usd' THEN r.amount ELSE 0 END) usd
             FROM returns r JOIN invoices i ON i.id=r.invoice_id WHERE (?='all' OR date(r.at)=?) GROUP BY 1,2",
            &dd,
        )?;
        for r in refunds {
            let at = rows.iter().position(|x| gs(x, "k") == gs(&r, "k") && gs(x, "phone") == gs(&r, "phone"));
            let i = match at {
                Some(i) => i,
                None => {
                    rows.push(obj! {"k" => gs(&r, "k"), "phone" => gs(&r, "phone"), "name" => gs(&r, "name"), "invoices" => 0, "main" => 0, "usd" => 0});
                    rows.len() - 1
                }
            };
            for (k, v) in [("ret_n", "n"), ("ret_qty", "qty"), ("ret_main", "main"), ("ret_usd", "usd")] {
                set(&mut rows[i], k, gi(&r, v));
            }
        }
        rows.sort_by_key(|r| -(gi(r, "main") - gi(r, "ret_main")));
        Ok(obj! {
            "date" => d.clone(), "rows" => rows,
            "days" => self.db.rows("SELECT DISTINCT day FROM invoices WHERE status='paid' ORDER BY day DESC LIMIT 30", p![])?,
            "staff" => if u.admin { self.db.rows("SELECT u.name,u.admin,COUNT(i.id) count,COALESCE(SUM(i.main),0) main,COALESCE(SUM(i.usd),0) usd FROM users u
                LEFT JOIN invoices i ON i.user_id=u.id AND i.status='paid' AND (?='all' OR i.day=?) WHERE u.deleted=0 GROUP BY u.id ORDER BY main DESC,u.id", &dd)? }
                else { self.db.rows("SELECT ? name,0 admin,COUNT(*) count,COALESCE(SUM(main),0) main,COALESCE(SUM(usd),0) usd FROM invoices WHERE status='paid' AND user_id=? AND (?='all' OR day=?)", p![u.name.clone(), u.id, d.clone(), d.clone()])? },
        })
    }

    pub(crate) fn customer_invoices(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["customers"])?;
        let d = day_filter(p, &self.scalar(TODAY)?);
        let mut rows = self.db.rows(
            "SELECT * FROM invoices WHERE status='paid' AND lower(trim(customer))=lower(trim(?)) AND phone=? AND (?='all' OR day=?) ORDER BY id DESC LIMIT 200",
            p![text(p, "name"), text(p, "phone"), d.clone(), d],
        )?;
        for r in rows.iter_mut() {
            let id = gi(r, "id");
            let n = self.db.one("SELECT SUM(qty) qty,SUM(returned) returned FROM sales WHERE invoice_id=?", p![id])?.unwrap_or(Value::Null);
            set(r, "qty", gi(&n, "qty"));
            set(r, "returned", gi(&n, "returned"));
            let f = self.db.rows("SELECT cur,SUM(amount) amount FROM returns WHERE invoice_id=? GROUP BY cur", p![id])?;
            set(r, "refunds", f);
        }
        Ok(Value::from(rows))
    }

    // ---- المديونون ----
    pub(crate) fn debts(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["debts"])?;
        let (q, lk) = like(p, "q");
        let left = "SUM(CASE cur WHEN 'usd' THEN 0 ELSE total-paid END) main,SUM(CASE cur WHEN 'usd' THEN total-paid ELSE 0 END) usd";
        Ok(obj! {
            "rows" => self.db.rows(&format!("SELECT MAX(person) name,phone,{left},COUNT(*) items,MAX(at) at FROM debts WHERE ?='' OR person LIKE ? OR phone LIKE ? GROUP BY lower(trim(person)),phone ORDER BY main DESC,usd DESC"), p![q, lk.clone(), lk])?,
            "total" => self.db.one(&format!("SELECT {left} FROM debts"), p![])?.unwrap_or(Value::Null),
        })
    }

    pub(crate) fn debt_person(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["debts"])?;
        let who = p![text(p, "name"), text(p, "phone")].to_vec();
        Ok(obj! {
            "items" => self.db.rows(&format!("SELECT * FROM debts WHERE {} ORDER BY id DESC", person_sql()), &who)?,
            "payments" => self.db.rows(&format!("SELECT * FROM debt_payments WHERE {} ORDER BY id DESC", person_sql()), &who)?,
        })
    }

    pub(crate) fn debt_pay(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["debts"])?;
        let (name, phone, c) = (need_text(p, "name", "الاسم")?, text(p, "phone"), cur(p));
        let amount = ranged(p, "amount", 1, MAX_MONEY, "المبلغ")?;
        let drawer = flag(p, "drawer");
        if drawer {
            u.need(&["cashier"])?;
        }
        let rows = self.db.rows(&format!("SELECT id,total-paid rest FROM debts WHERE {} AND cur=? AND total>paid ORDER BY id", person_sql()), p![name.clone(), phone.clone(), c])?;
        if amount > rows.iter().map(|r| gi(r, "rest")).sum::<i64>() {
            return Err("المبلغ أكبر من الدين المتبقي بهذه العملة.".into());
        }
        let mut left = amount;
        for r in rows {
            let pay = left.min(gi(&r, "rest"));
            self.db.exec("UPDATE debts SET paid=paid+? WHERE id=?", p![pay, gi(&r, "id")])?;
            left -= pay;
        }
        self.db.exec(
            &format!("INSERT INTO debt_payments(person,phone,amount,cur,note,at,user,user_id,drawer) VALUES(?,?,?,?,?,{NOW},?,?,?)"),
            p![name, phone, amount, c, text(p, "note"), u.name.clone(), u.id, drawer],
        )?;
        Ok(Value::Null)
    }

    // ---- المشتريات ----
    pub(crate) fn purchase_data(&self, u: &User) -> R<Value> {
        u.need(&["purchase"])?;
        Ok(obj! {
            "products" => self.db.rows(&format!("SELECT p.id,p.name,COALESCE(p.barcode,'') barcode,p.cur,p.buy,p.sell,p.stock,p.is_used FROM products p JOIN departments d ON d.id=p.department_id
                WHERE p.active=1 AND p.is_balance=0 AND d.is_lines=0{} ORDER BY p.name", u.dept_sql("p.department_id")), p![])?,
            "departments" => self.db.rows(&format!("SELECT d.id,d.name FROM departments d WHERE d.is_lines=0{} ORDER BY d.name", u.dept_sql("d.id")), p![])?,
            "recent" => self.db.rows(&format!("SELECT * FROM purchases WHERE day={TODAY} ORDER BY id DESC LIMIT 15"), p![])?,
        })
    }

    /// رأس فاتورة شراء برقم متسلسل لليوم
    fn purchase_new(&self, u: &User, p: &Value, drawer: bool) -> R<i64> {
        let pre = format!("P-{}-", self.scalar("strftime('%Y%m%d','now','localtime')")?);
        let n = self.db.int("SELECT COALESCE(MAX(CAST(substr(number,12) AS INTEGER)),0) FROM purchases WHERE number LIKE ?", p![format!("{pre}%")])?;
        let rid = text(p, "rid");
        self.db.insert(
            &format!("INSERT INTO purchases(number,rid,seller,phone,id_no,notes,drawer,user_id,user,at,day) VALUES(?,?,?,?,?,?,?,?,?,{NOW},{TODAY})"),
            p![format!("{pre}{:03}", n + 1), if rid.is_empty() { Value::Null } else { Value::from(rid) }, seller_name(p), clean(&text(p, "phone")), clean(&text(p, "id_no")), text(p, "notes"), drawer, u.id, u.name.clone()],
        )
    }

    // ---- شراء الخطوط ----
    pub(crate) fn lines_purchase_data(&self, u: &User) -> R<Value> {
        u.need(&["lines_purchase"])?;
        Ok(obj! {
            "products" => self.db.rows(&format!("SELECT p.id,p.name,p.cur,p.buy,p.sell,(SELECT COUNT(*) FROM serials s WHERE s.product_id=p.id AND s.status='in_stock') free
                FROM products p JOIN departments d ON d.id=p.department_id WHERE p.active=1 AND p.is_balance=0 AND d.is_lines=1{} ORDER BY p.name", u.dept_sql("p.department_id")), p![])?,
            "departments" => self.db.rows(&format!("SELECT d.id,d.name FROM departments d WHERE d.is_lines=1{} ORDER BY d.name", u.dept_sql("d.id")), p![])?,
            "recent" => self.db.rows("SELECT p.*,(SELECT group_concat(i.name||' ×'||i.qty,'، ') FROM purchase_items i WHERE i.purchase_id=p.id) items FROM purchases p
                WHERE EXISTS(SELECT 1 FROM purchase_items i WHERE i.purchase_id=p.id AND i.serials<>'') ORDER BY p.id DESC LIMIT 30", p![])?,
        })
    }

    /// فحص سيريالات قبل إدراجها في الفاتورة. لا يحفظ شيئاً.
    pub(crate) fn lines_purchase_check(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["lines_purchase"])?;
        let (mut fresh, mut dups) = (Vec::new(), Vec::new());
        for s in stock::serial_list(p, "serials")? {
            let old = self.db.one("SELECT p.name,s.status FROM serials s JOIN products p ON p.id=s.product_id WHERE s.serial=? UNION ALL SELECT name,'' FROM products WHERE barcode=?", p![s.clone(), s.clone()])?;
            match old {
                Some(o) => dups.push(obj! {"serial" => s, "name" => gs(&o, "name"), "status" => gs(&o, "status")}),
                None => fresh.push(Value::from(s)),
            }
        }
        Ok(obj! {"fresh" => fresh, "dups" => dups})
    }

    pub(crate) fn lines_purchase_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["lines_purchase"])?;
        let rid = text(p, "rid");
        if !rid.is_empty() {
            let old = self.db.int("SELECT id FROM purchases WHERE rid=? AND user_id=?", p![rid, u.id])?;
            if old > 0 {
                return Ok(Value::from(old));
            }
        }
        let drawer = flag(p, "drawer");
        if drawer && !u.can("cashier") {
            return Err("الدفع من صندوق الكاشير متاح للكاشير والمدير فقط.".into());
        }
        let items = list(p, "items");
        if items.is_empty() || items.len() > 80 {
            return Err("أضف خطاً واحداً على الأقل إلى فاتورة الشراء.".into());
        }
        let id = self.purchase_new(u, p, drawer)?;
        let mut total = Two::default();
        for it in items {
            let serials = stock::serial_list(it, "serials")?;
            if serials.is_empty() {
                return Err("توجد مادة بدون سيريالات. امسح خطوطها أو احذفها من الفاتورة.".into());
            }
            let qty = serials.len() as i64;
            let (cost, sell) = (money(it, "cost", "سعر الشراء")?, money(it, "sell", "سعر البيع")?);
            let pr = if num(it, "product_id")? > 0 {
                self.product(num(it, "product_id")?)?
            } else {
                let name = need_text(it, "name", "اسم مادة الخط")?;
                let dep = num(it, "department_id")?;
                if gi(&self.dept(dep)?, "is_lines") != 1 || !u.sees(dep) {
                    return Err("اختر قسم خطوط مسموحاً لك.".into());
                }
                if sell == 0 {
                    return Err(format!("أدخل سعر البيع للمادة الجديدة ({name})"));
                }
                if self.db.int("SELECT COUNT(*) FROM products WHERE active=1 AND name=? AND department_id=?", p![name.clone(), dep])? > 0 {
                    return Err(format!("المادة «{name}» موجودة مسبقاً. اخترها من القائمة بدل إنشائها."));
                }
                self.product_new(&name, dep, cur(it), sell, false)?
            };
            let (pid, c) = (gi(&pr, "id"), gs(&pr, "cur"));
            if gi(&pr, "is_lines") != 1 || !u.sees(gi(&pr, "department_id")) {
                return Err("اختر مادة من قسم الخطوط.".into());
            }
            self.db.exec("UPDATE products SET buy=?,sell=? WHERE id=?", p![average(&pr, qty, cost), if sell > 0 { sell } else { gi(&pr, "sell") }, pid])?;
            let raw: Vec<Value> = serials.iter().map(|s| Value::from(s.clone())).collect();
            let r = self.add_serials(pid, &raw)?;
            let dups = list(&r, "dups");
            if !dups.is_empty() {
                let few: Vec<String> = dups.iter().take(5).map(|d| gs(d, "serial")).collect();
                return Err(format!("لم تُحفظ الفاتورة: {} سيريال موجود مسبقاً ({}). احذفه من القائمة ثم احفظ.", dups.len(), few.join("، ")));
            }
            for s in &serials {
                self.db.exec("UPDATE serials SET purchase_id=? WHERE serial=?", p![id, s.clone()])?;
            }
            self.db.exec(
                "INSERT INTO purchase_items(purchase_id,product_id,name,qty,cost,cur,serials) VALUES(?,?,?,?,?,?,?)",
                p![id, pid, gs(&pr, "name"), qty, cost, c.clone(), serials.join("\n")],
            )?;
            total.add(&c, qty * cost);
        }
        self.db.exec("UPDATE purchases SET main=?,usd=? WHERE id=?", p![total.main, total.usd, id])?;
        Ok(Value::from(id))
    }

    // ---- سجل المشتريات (أرشيف فقط) ----
    pub(crate) fn archives(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["archive"])?;
        let (q, lk) = like(p, "q");
        let day = |k: &str| Some(text(p, k)).filter(|d| valid_day(d)).unwrap_or_default();
        let (from, to) = (day("from"), day("to"));
        let cond = "(?='' OR a.day>=?) AND (?='' OR a.day<=?) AND (?='' OR a.seller LIKE ? OR a.phone LIKE ? OR a.number LIKE ? OR a.notes LIKE ? OR EXISTS(SELECT 1 FROM archive_items i WHERE i.archive_id=a.id AND (i.name LIKE ? OR i.imei LIKE ?)))";
        let args = p![from.clone(), from, to.clone(), to, q, lk.clone(), lk.clone(), lk.clone(), lk.clone(), lk.clone(), lk].to_vec();
        Ok(obj! {
            "sum" => self.db.one(&format!("SELECT COUNT(*) n,COALESCE(SUM(main),0) main,COALESCE(SUM(usd),0) usd FROM archives a WHERE a.status='active' AND {cond}"), &args)?.unwrap_or(Value::Null),
            "rows" => self.db.rows(&format!("SELECT a.*,(SELECT group_concat(i.name||' ×'||i.qty,'، ') FROM archive_items i WHERE i.archive_id=a.id) items FROM archives a WHERE {cond} ORDER BY a.day DESC,a.id DESC LIMIT 300"), &args)?,
            "names" => self.db.rows("SELECT DISTINCT name FROM archive_items ORDER BY name LIMIT 1000", p![])?,
            "sellers" => self.db.rows("SELECT DISTINCT seller name FROM archives ORDER BY seller LIMIT 500", p![])?,
        })
    }

    pub(crate) fn archive(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["archive"])?;
        let mut r = self.db.one("SELECT * FROM archives WHERE id=?", p![num(p, "id")?])?.ok_or("السجل غير موجود.")?;
        let i = self.db.rows("SELECT * FROM archive_items WHERE archive_id=? ORDER BY id", p![gi(&r, "id")])?;
        set(&mut r, "items", i);
        Ok(r)
    }

    pub(crate) fn archive_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["archive"])?;
        let rid = text(p, "rid");
        if !rid.is_empty() {
            let old = self.db.int("SELECT id FROM archives WHERE rid=? AND user_id=?", p![rid.clone(), u.id])?;
            if old > 0 {
                return Ok(Value::from(old));
            }
        }
        let items = list(p, "items");
        if items.is_empty() || items.len() > 200 {
            return Err("أضف مادة واحدة على الأقل (وحتى 200 مادة).".into());
        }
        let day = match text(p, "day") {
            d if d.is_empty() => self.scalar(TODAY)?,
            d if valid_day(&d) => d,
            _ => return Err("التاريخ غير صحيح".into()),
        };
        let pre = format!("A-{}-", day.replace('-', ""));
        let n = self.db.int("SELECT COALESCE(MAX(CAST(substr(number,12) AS INTEGER)),0) FROM archives WHERE number LIKE ?", p![format!("{pre}%")])?;
        let id = self.db.insert(
            &format!("INSERT INTO archives(number,rid,seller,phone,id_no,notes,day,user_id,user,at) VALUES(?,?,?,?,?,?,?,?,?,{NOW})"),
            p![format!("{pre}{:03}", n + 1), if rid.is_empty() { Value::Null } else { Value::from(rid) }, seller_name(p), clean(&text(p, "phone")), clean(&text(p, "id_no")), text(p, "notes"), day, u.id, u.name.clone()],
        )?;
        let mut total = Two::default();
        for it in items {
            let (qty, cost, c) = (ranged(it, "qty", 1, 100_000, "الكمية")?, money(it, "cost", "سعر الشراء")?, cur(it));
            self.db.exec(
                "INSERT INTO archive_items(archive_id,name,used,qty,cost,cur,imei) VALUES(?,?,?,?,?,?,?)",
                p![id, need_text(it, "name", "اسم المادة")?, flag(it, "used"), qty, cost, c, clean(&text(it, "imei"))],
            )?;
            total.add(c, qty * cost);
        }
        self.db.exec("UPDATE archives SET main=?,usd=? WHERE id=?", p![total.main, total.usd, id])?;
        Ok(Value::from(id))
    }

    pub(crate) fn archive_cancel(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["archive"])?;
        u.need(&["admin"])?;
        if self.db.exec("UPDATE archives SET status='cancelled',cancelled_by=? WHERE id=? AND status='active'", p![u.name.clone(), num(p, "id")?])? == 0 {
            return Err("السجل غير موجود أو ملغى مسبقاً.".into());
        }
        Ok(Value::Null)
    }

    pub(crate) fn purchase_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["purchase"])?;
        let rid = text(p, "rid");
        if !rid.is_empty() {
            let old = self.db.int("SELECT id FROM purchases WHERE rid=? AND user_id=?", p![rid.clone(), u.id])?;
            if old > 0 {
                return Ok(Value::from(old));
            }
        }
        let drawer = flag(p, "drawer");
        if drawer && !u.can("cashier") {
            return Err("الدفع من صندوق الكاشير متاح للكاشير والمدير فقط.".into());
        }
        let items = list(p, "items");
        if items.is_empty() || items.len() > 80 {
            return Err("أضف مادة واحدة على الأقل إلى فاتورة الشراء (وحتى 80 مادة).".into());
        }
        let id = self.purchase_new(u, p, drawer)?;
        let mut total = Two::default();
        for it in items {
            let qty = ranged(it, "qty", 1, 100_000, "الكمية")?;
            let cost = money(it, "cost", "سعر الشراء")?;
            let sell = money(it, "sell", "سعر البيع")?;
            let mut used = flag(it, "used");
            const TAG: &str = "(مستعمل)";
            // تحديد المادة الهدف: المستعمل يُحفظ كمادة منفصلة باسم «... (مستعمل)»
            let (name, dep, c, price) = if num(it, "product_id")? > 0 {
                let b = self.product(num(it, "product_id")?)?;
                if gi(&b, "is_balance") == 1 || gi(&b, "is_lines") == 1 {
                    return Err("مادة غير صالحة للشراء".into());
                }
                let is_used = gi(&b, "is_used") == 1 || gs(&b, "name").ends_with(TAG);
                used |= is_used;
                let name = if used && !is_used { format!("{} {TAG}", gs(&b, "name")) } else { gs(&b, "name") };
                (name, gi(&b, "department_id"), if gs(&b, "cur") == "usd" { "usd" } else { "main" }, if sell > 0 { sell } else { gi(&b, "sell") })
            } else {
                let mut name = need_text(it, "name", "اسم المادة الجديدة")?;
                if used && !name.ends_with(TAG) {
                    name = format!("{name} {TAG}");
                }
                if sell == 0 {
                    return Err(format!("أدخل سعر البيع للمادة الجديدة ({name})"));
                }
                (name, num(it, "department_id")?, cur(it), sell)
            };
            if gi(&self.dept(dep)?, "is_lines") == 1 || !u.sees(dep) {
                return Err("قسم غير صالح للشراء".into());
            }
            let direct = if num(it, "product_id")? > 0 { self.db.int("SELECT id FROM products WHERE id=? AND name=?", p![num(it, "product_id")?, name.clone()])? } else { 0 };
            let mut pid = if direct > 0 { direct } else { self.db.int("SELECT id FROM products WHERE active=1 AND is_balance=0 AND name=? AND department_id=? AND cur=?", p![name.clone(), dep, c])? };
            if pid == 0 {
                pid = gi(&self.product_new(&name, dep, c, price, used)?, "id");
            }
            let t = self.product(pid)?;
            let avg = average(&t, qty, cost);
            self.db.exec("UPDATE products SET stock=stock+?,buy=?,sell=? WHERE id=?", p![qty, avg, if sell > 0 { sell } else { gi(&t, "sell") }, pid])?;
            self.db.exec(
                "INSERT INTO purchase_items(purchase_id,product_id,name,used,qty,cost,cur,imei) VALUES(?,?,?,?,?,?,?,?)",
                p![id, pid, name, used, qty, cost, c, clean(&text(it, "imei"))],
            )?;
            total.add(c, qty * cost);
        }
        self.db.exec("UPDATE purchases SET main=?,usd=? WHERE id=?", p![total.main, total.usd, id])?;
        Ok(Value::from(id))
    }

    pub(crate) fn purchase(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["purchase", "purchases_log", "lines_purchase"])?;
        let mut r = self.db.one("SELECT * FROM purchases WHERE id=?", p![num(p, "id")?])?.ok_or("فاتورة الشراء غير موجودة.")?;
        let i = self.db.rows("SELECT * FROM purchase_items WHERE purchase_id=? ORDER BY id", p![gi(&r, "id")])?;
        // موظف شراء الخطوط يرى فواتير الخطوط فقط
        if i.iter().all(|x| gs(x, "serials").is_empty()) {
            u.need(&["purchase", "purchases_log"])?;
        }
        set(&mut r, "items", i);
        Ok(r)
    }

    pub(crate) fn purchases(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["purchases_log"])?;
        let d = day_filter(p, &self.scalar(TODAY)?);
        let (q, lk) = like(p, "q");
        Ok(Value::from(self.db.rows(
            "SELECT p.*,(SELECT group_concat(i.name||' ×'||i.qty,'، ') FROM purchase_items i WHERE i.purchase_id=p.id) items FROM purchases p
             WHERE (?='all' OR p.day=?) AND (?='' OR p.seller LIKE ? OR p.number LIKE ? OR EXISTS(SELECT 1 FROM purchase_items i WHERE i.purchase_id=p.id AND (i.name LIKE ? OR i.imei LIKE ? OR i.serials LIKE ?)))
             ORDER BY p.id DESC LIMIT 500",
            p![d.clone(), d, q, lk.clone(), lk.clone(), lk.clone(), lk.clone(), lk],
        )?))
    }

    pub(crate) fn purchase_cancel(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["admin"])?;
        let id = num(p, "id")?;
        let r = self.db.one("SELECT * FROM purchases WHERE id=? AND status='active'", p![id])?.ok_or("هذه الفاتورة غير موجودة أو ملغاة مسبقاً.")?;
        if has(&r, "shift_id") {
            return Err("لا يمكن إلغاء شراء دخل في وردية كاشير مُصفّرة.".into());
        }
        // فاتورة خطوط: تُسحب سيريالاتها نفسها، ولا تُلغى إن بيع أو حُجز أو تلف أي خط منها
        let gone = self.db.int("SELECT COUNT(*) FROM serials WHERE purchase_id=? AND status<>'in_stock'", p![id])?;
        if gone > 0 {
            return Err(format!("لا يمكن الإلغاء: {gone} خط من هذه الفاتورة مباع أو محجوز أو تالف."));
        }
        for s in self.db.rows("SELECT product_id,COUNT(*) n FROM serials WHERE purchase_id=? GROUP BY product_id", p![id])? {
            self.db.exec("UPDATE products SET stock=stock-? WHERE id=?", p![gi(&s, "n"), gi(&s, "product_id")])?;
        }
        self.db.exec("DELETE FROM serials WHERE purchase_id=?", p![id])?;
        for i in self.db.rows("SELECT product_id,name,qty FROM purchase_items WHERE purchase_id=? AND serials=''", p![id])? {
            if self.db.exec("UPDATE products SET stock=stock-? WHERE id=? AND stock-reserved>=?", p![gi(&i, "qty"), gi(&i, "product_id"), gi(&i, "qty")])? == 0 {
                return Err(format!("لا يمكن الإلغاء: كمية ({}) المتاحة الآن أقل من الكمية المشتراة (بيع جزء منها).", gs(&i, "name")));
            }
        }
        self.db.exec("UPDATE purchases SET status='cancelled',cancelled_by=? WHERE id=?", p![u.name.clone(), id])?;
        Ok(Value::Null)
    }

    // ---- سجل بيع الأقسام ----
    pub(crate) fn sales_log(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["sales_log"])?;
        let d = day_filter(p, &self.scalar(TODAY)?);
        let own = u.dept_sql("p.department_id");
        let sums = "SUM(s.qty-s.returned) qty,SUM(s.returned) returned,SUM(CASE s.cur WHEN 'usd' THEN 0 ELSE (s.qty-s.returned)*s.price END) main,SUM(CASE s.cur WHEN 'usd' THEN (s.qty-s.returned)*s.price ELSE 0 END) usd,
            SUM(CASE s.cur WHEN 'usd' THEN 0 ELSE (s.qty-s.returned)*(s.price-s.cost) END) profit_main,SUM(CASE s.cur WHEN 'usd' THEN (s.qty-s.returned)*(s.price-s.cost) ELSE 0 END) profit_usd";
        let from = format!("FROM sales s JOIN invoices i ON i.id=s.invoice_id JOIN products p ON p.id=s.product_id WHERE i.day=? AND i.status IN ('paid','debt'){own}");
        let mut depts = self.db.rows(&format!("SELECT d.id,d.name,x.* FROM departments d LEFT JOIN (SELECT p.department_id dep,{sums} {from} GROUP BY 1) x ON x.dep=d.id WHERE 1=1{} ORDER BY d.name", u.dept_sql("d.id")), p![d.clone()])?;
        let mut rows = self.db.rows(&format!("SELECT s.name,{sums} {from} AND p.department_id=? GROUP BY s.product_id,s.name ORDER BY qty DESC,s.name"), p![d.clone(), num(p, "dept")?])?;
        if !u.admin {
            for r in depts.iter_mut().chain(rows.iter_mut()) {
                if let Some(m) = r.as_object_mut() {
                    m.remove("profit_main");
                    m.remove("profit_usd");
                }
            }
        }
        Ok(obj! {"date" => d, "departments" => depts, "rows" => rows})
    }
}
