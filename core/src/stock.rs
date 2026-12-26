//! المواد، المخزن، الخطوط، التوالف، الجرد، بطاقات الرصيد.
use crate::*;

const PRODUCT: &str = "SELECT p.id,p.barcode,p.name,p.buy,p.sell,p.cur,p.stock,p.reserved,p.damaged,p.department_id,p.is_balance,p.pool,p.markup_type,p.markup,p.is_used,p.img,p.created_at,d.name department,d.is_lines
  FROM products p JOIN departments d ON d.id=p.department_id WHERE p.active=1";

/// قائمة سيريالات نظيفة بلا تكرار
pub(crate) fn serial_list(p: &Value, k: &str) -> R<Vec<String>> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for v in list(p, k).iter().filter_map(|v| v.as_str()) {
        let s: String = clean(v).chars().take(64).collect();
        if !s.is_empty() && seen.insert(s.to_lowercase()) {
            out.push(s);
        }
    }
    if out.len() > MAX_LINES {
        return Err(format!("الحد الأعلى {MAX_LINES} خط في المرة الواحدة."));
    }
    Ok(out)
}
const MAX_LINES: usize = 5000;

impl App {
    pub(crate) fn product(&self, id: i64) -> R<Value> {
        self.db.one(&format!("{PRODUCT} AND p.id=?"), p![id])?.ok_or_else(|| "المادة غير موجودة".to_string())
    }
    /// باركود داخلي بصيغة EAN-13 يبدأ بـ 20 (نطاق مخصص للاستخدام الداخلي في المتاجر)
    fn new_barcode(&self) -> R<String> {
        loop {
            let r = self.db.int("SELECT abs(random()) % 10000000000", p![])?;
            let base = format!("20{r:010}");
            let sum: u32 = base.bytes().enumerate().map(|(i, b)| (b - b'0') as u32 * if i % 2 == 0 { 1 } else { 3 }).sum();
            let code = format!("{base}{}", (10 - sum % 10) % 10);
            if self.db.int("SELECT COUNT(*) FROM products WHERE barcode=?", p![code.clone()])? == 0 {
                return Ok(code);
            }
        }
    }
    /// مادة جديدة برصيد صفر (تُستعمل من الشراء)
    pub(crate) fn product_new(&self, name: &str, dep: i64, c: &str, sell: i64, used: bool) -> R<Value> {
        let id = self.db.insert(
            &format!("INSERT INTO products(barcode,name,sell,cur,department_id,is_used,created_at) VALUES(?,?,?,?,?,?,{NOW})"),
            p![self.new_barcode()?, name, sell, c, dep, used],
        )?;
        self.product(id)
    }
    fn prices(&self, id: i64) -> R<Vec<Value>> {
        self.db.rows("SELECT label,price FROM product_prices WHERE product_id=? ORDER BY id", p![id])
    }

    // ---- إدارة المواد ----
    pub(crate) fn materials(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["admin"])?;
        let (q, lk) = like(p, "q");
        let dep = num(p, "dept")?;
        let page = num(p, "page")?.max(1);
        let cond = " AND (?='' OR p.name LIKE ? OR p.barcode LIKE ?) AND (?=0 OR p.department_id=?)";
        let own = u.dept_sql("p.department_id");
        let args = p![q, lk.clone(), lk, dep, dep].to_vec();
        let live = "(p.is_balance=1 OR p.stock>0)";
        let low = if flag(p, "low") { " AND p.is_balance=0 AND p.stock<3" } else { "" };
        let base = format!("{PRODUCT}{cond}{own}");
        let count = self.db.int(&format!("SELECT COUNT(*) FROM ({base} AND {live}{low})"), &args)?;
        let mut rows = self.db.rows(&format!("{base} AND {live}{low} ORDER BY p.id DESC LIMIT 50 OFFSET {}", (page.min(100_000) - 1) * 50), &args)?;
        for r in rows.iter_mut() {
            let n = self.db.int("SELECT COUNT(*) FROM product_prices WHERE product_id=?", p![gi(r, "id")])?;
            set(r, "prices", n);
        }
        Ok(obj! {
            "rows" => rows, "count" => count, "page" => page,
            "pieces" => self.db.int(&format!("SELECT COALESCE(SUM(p.stock),0) FROM products p WHERE p.active=1{own}"), p![])?,
            "finished" => self.db.rows(&format!("{base} AND p.is_balance=0 AND p.stock=0 ORDER BY p.name LIMIT 500"), &args)?,
        })
    }

    pub(crate) fn product_get(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["admin", "lines_stock"])?;
        let id = num(p, "id")?;
        let mut r = self.product(id)?;
        set(&mut r, "extra", self.prices(id)?);
        Ok(r)
    }

    pub(crate) fn images(&self, p: &Value) -> R<Value> {
        let mut out = obj! {};
        for id in list(p, "ids").iter().take(60).filter_map(|v| v.as_i64()) {
            if let Some(r) = self.db.one("SELECT data FROM product_images WHERE product_id=?", p![id])? {
                set(&mut out, &id.to_string(), gs(&r, "data"));
            }
        }
        Ok(out)
    }

    pub(crate) fn product_save(&self, u: &User, p: &Value) -> R<Value> {
        let id = num(p, "id")?;
        let dep = num(p, "department_id")?;
        let is_lines = gi(&self.dept(dep)?, "is_lines") == 1;
        // موظف مخزن الخطوط يضيف ويعدل مواد الخطوط فقط
        if !(is_lines && u.can("lines_stock")) {
            u.need(&["admin"])?;
        }
        if !u.sees(dep) {
            return Err("القسم غير مسموح لك.".into());
        }
        let name = need_text(p, "name", "اسم المادة")?;
        let (buy, sell, c) = (money(p, "buy", "سعر الشراء")?, money(p, "sell", "سعر البيع")?, cur(p));
        let mut code = clean(&text(p, "barcode"));
        if code.is_empty() || flag(p, "new_barcode") {
            code = self.new_barcode()?;
        }
        if self.db.int("SELECT COUNT(*) FROM products WHERE barcode=? AND id<>?", p![code.clone(), id])? > 0 {
            return Err("هذا الباركود مستخدم لمادة أخرى!".into());
        }
        if self.db.int("SELECT COUNT(*) FROM serials WHERE serial=?", p![code.clone()])? > 0 {
            return Err("هذا الباركود مسجل كسيريال لخط".into());
        }
        let stock = if is_lines { 0 } else { ranged(p, "stock", 0, MAX_QTY, "الكمية")? };
        let id = if id > 0 {
            let old = self.product(id)?;
            if gi(&old, "is_balance") == 1 {
                return Err("تعديل بطاقات الرصيد يتم من صفحة «الأرصدة».".into());
            }
            let was = gi(&old, "is_lines") == 1;
            if was != is_lines
                && (gi(&old, "stock") + gi(&old, "damaged") > 0 || self.db.int("SELECT COUNT(*) FROM serials WHERE product_id=?", p![id])? > 0)
            {
                return Err("لا يمكن نقل مادة لها مخزون/سيريالات بين قسم الخطوط والأقسام العادية.".into());
            }
            if gs(&old, "cur") != c && gi(&old, "reserved") > 0 {
                return Err("للمادة طلبات بانتظار الكاشير. أكملها قبل تغيير العملة.".into());
            }
            let stock = if is_lines { gi(&old, "stock") } else { stock };
            if stock < gi(&old, "reserved") {
                return Err(format!("الكمية أقل من المحجوز عند الكاشير ({})", gi(&old, "reserved")));
            }
            self.db.exec(
                "UPDATE products SET barcode=?,name=?,buy=?,sell=?,cur=?,stock=?,department_id=? WHERE id=?",
                p![code, name, buy, sell, c, stock, dep, id],
            )?;
            id
        } else {
            self.db.insert(
                &format!("INSERT INTO products(barcode,name,buy,sell,cur,stock,department_id,created_at) VALUES(?,?,?,?,?,?,?,{NOW})"),
                p![code, name, buy, sell, c, stock, dep],
            )?
        };
        if has(p, "extra") {
            self.db.exec("DELETE FROM product_prices WHERE product_id=?", p![id])?;
            for e in list(p, "extra").iter().take(20) {
                let price = money(e, "price", "السعر الإضافي")?;
                if price > 0 {
                    let label: String = text(e, "label").chars().take(40).collect();
                    self.db.exec("INSERT INTO product_prices(product_id,label,price) VALUES(?,?,?)", p![id, label, price])?;
                }
            }
        }
        if let Some(img) = p.get("image").and_then(|v| v.as_str()) {
            if img.is_empty() {
                self.db.exec("DELETE FROM product_images WHERE product_id=?", p![id])?;
                self.db.exec("UPDATE products SET img=0 WHERE id=?", p![id])?;
            } else {
                if !img.starts_with("data:image/") || img.len() > 300_000 {
                    return Err("الصورة غير صالحة أو كبيرة جداً".into());
                }
                self.db.exec("INSERT INTO product_images VALUES(?,?) ON CONFLICT(product_id) DO UPDATE SET data=excluded.data", p![id, img])?;
                self.db.exec("UPDATE products SET img=(SELECT COALESCE(MAX(img),0)+1 FROM products) WHERE id=?", p![id])?;
            }
        }
        let mut out = obj! {"id" => id};
        if is_lines && !list(p, "serials").is_empty() {
            set(&mut out, "serials", self.add_serials(id, list(p, "serials"))?);
        }
        Ok(out)
    }

    pub(crate) fn product_delete(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["admin"])?;
        let id = num(p, "id")?;
        let pr = self.product(id)?;
        if gi(&pr, "is_balance") == 1 {
            return Err("بطاقات الرصيد تُحذف من صفحة «الأرصدة».".into());
        }
        if gi(&pr, "reserved") > 0 {
            return Err("لا يمكن حذف المادة: منها كمية محجوزة في فواتير بانتظار الكاشير.".into());
        }
        self.db.exec("DELETE FROM serials WHERE product_id=? AND status IN ('in_stock','damaged')", p![id])?;
        self.db.exec("DELETE FROM product_images WHERE product_id=?", p![id])?;
        self.db.exec("DELETE FROM product_prices WHERE product_id=?", p![id])?;
        self.db.exec("UPDATE products SET active=0, barcode=NULL, stock=0, damaged=0, img=0 WHERE id=?", p![id])?;
        Ok(Value::Null)
    }

    // ---- المخزن ----
    pub(crate) fn inventory(&self, u: &User, _p: &Value) -> R<Value> {
        u.need(&["inventory"])?;
        let own = u.dept_sql("p.department_id");
        let base = format!("{PRODUCT} AND p.is_balance=0 AND d.is_lines=0{own}");
        Ok(obj! {
            "rows" => self.db.rows(&format!("{base} AND p.stock>0 ORDER BY p.id DESC"), p![])?,
            "finished" => self.db.rows(&format!("{base} AND p.stock=0 ORDER BY p.name"), p![])?,
        })
    }

    // ---- الخطوط ----
    pub(crate) fn add_serials(&self, product: i64, raw: &[Value]) -> R<Value> {
        let mut added = 0i64;
        let mut dups: Vec<Value> = Vec::new();
        for s in raw.iter().filter_map(|v| v.as_str()) {
            let s: String = clean(s).chars().take(64).collect();
            if s.is_empty() {
                continue;
            }
            let old = self.db.one("SELECT s.id,s.status,p.name FROM serials s JOIN products p ON p.id=s.product_id WHERE s.serial=?", p![s.clone()])?;
            if old.is_some() || self.db.int("SELECT COUNT(*) FROM products WHERE barcode=?", p![s.clone()])? > 0 {
                let o = old.unwrap_or(obj! {"name" => "باركود مادة", "status" => ""});
                dups.push(obj! {"serial" => s, "name" => gs(&o, "name"), "status" => gs(&o, "status")});
                continue;
            }
            self.db.exec(&format!("INSERT INTO serials(product_id,serial,at) VALUES(?,?,{NOW})"), p![product, s])?;
            added += 1;
        }
        self.db.exec("UPDATE products SET stock=stock+? WHERE id=?", p![added, product])?;
        let available = self.db.int("SELECT COUNT(*) FROM serials WHERE product_id=? AND status='in_stock'", p![product])?;
        Ok(obj! {"added" => added, "dups" => dups, "available" => available})
    }

    pub(crate) fn lines(&self, u: &User) -> R<Value> {
        u.need(&["lines_stock"])?;
        let c = |s: &str| format!("(SELECT COUNT(*) FROM serials s WHERE s.product_id=p.id AND s.status='{s}')");
        Ok(Value::from(self.db.rows(
            &format!(
                "SELECT p.id,p.name,p.barcode,p.sell,p.buy,p.cur,p.department_id,{} in_stock,{} reserved,{} sold,{} damaged FROM products p JOIN departments d ON d.id=p.department_id
                 WHERE p.active=1 AND d.is_lines=1{} ORDER BY p.name",
                c("in_stock"), c("reserved"), c("sold"), c("damaged"), u.dept_sql("p.department_id")
            ),
            p![],
        )?))
    }

    pub(crate) fn serials(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["lines_stock"])?;
        let (q, lk) = like(p, "q");
        let (pid, st) = (num(p, "product_id")?, text(p, "status"));
        Ok(Value::from(self.db.rows(
            &format!(
                "SELECT s.id,s.serial,s.status,s.at,p.name,COALESCE(i.number,'') number,COALESCE(i.customer,'') customer,i.id invoice_id FROM serials s
                 JOIN products p ON p.id=s.product_id LEFT JOIN sales x ON x.id=s.sale_id LEFT JOIN invoices i ON i.id=x.invoice_id
                 WHERE (?='' OR s.serial LIKE ? OR p.name LIKE ?) AND (?=0 OR s.product_id=?) AND (?='' OR s.status=?){} ORDER BY s.id DESC LIMIT 500",
                u.dept_sql("p.department_id")
            ),
            p![q, lk.clone(), lk, pid, pid, st.clone(), st],
        )?))
    }

    pub(crate) fn serials_add(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["lines_stock", "admin"])?;
        let pr = self.product(num(p, "product_id")?)?;
        if gi(&pr, "is_lines") != 1 {
            return Err("اختر مادة من قسم الخطوط.".into());
        }
        if list(p, "serials").is_empty() {
            return Err("اكتب سيريالاً واحداً على الأقل.".into());
        }
        self.add_serials(gi(&pr, "id"), list(p, "serials"))
    }

    pub(crate) fn serial_delete(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["lines_stock"])?;
        let s = self.db.one("SELECT * FROM serials WHERE id=? AND status='in_stock'", p![num(p, "id")?])?.ok_or("يمكن حذف السيريالات المتوفرة في المخزن فقط.")?;
        self.db.exec("DELETE FROM serials WHERE id=?", p![gi(&s, "id")])?;
        self.db.exec("UPDATE products SET stock=stock-1 WHERE id=?", p![gi(&s, "product_id")])?;
        Ok(Value::Null)
    }

    // ---- التوالف ----
    pub(crate) fn damaged(&self, u: &User) -> R<Value> {
        u.need(&["damaged"])?;
        let own = u.dept_sql("p.department_id");
        Ok(obj! {
            "products" => self.db.rows(&format!("{PRODUCT} AND p.is_balance=0{own} ORDER BY p.name"), p![])?,
            "serials" => self.db.rows(&format!("SELECT s.product_id,s.serial,s.status FROM serials s JOIN products p ON p.id=s.product_id WHERE s.status IN ('in_stock','damaged'){own} ORDER BY s.serial"), p![])?,
            "log" => self.db.rows("SELECT * FROM damaged_log ORDER BY id DESC LIMIT 150", p![])?,
        })
    }

    pub(crate) fn damaged_move(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["damaged"])?;
        let pr = self.product(num(p, "product_id")?)?;
        let id = gi(&pr, "id");
        let back = text(p, "dir") == "restore";
        let mut reason = need_text(p, "reason", "السبب")?;
        if gi(&pr, "is_balance") == 1 || !u.sees(gi(&pr, "department_id")) {
            return Err("المادة غير موجودة.".into());
        }
        let mut qty = 1;
        if gi(&pr, "is_lines") == 1 {
            let s = clean(&text(p, "serial"));
            let (from, to) = if back { ("damaged", "in_stock") } else { ("in_stock", "damaged") };
            if self.db.exec("UPDATE serials SET status=? WHERE serial=? AND product_id=? AND status=?", p![to, s.clone(), id, from])? == 0 {
                return Err("اختر سيريالاً صالحاً للمادة (متوفراً للتحويل، أو تالفاً للإرجاع).".into());
            }
            reason = format!("{reason} (SN: {s})");
        } else {
            qty = ranged(p, "qty", 1, MAX_QTY, "الكمية")?;
        }
        let free = gi(&pr, "stock") - gi(&pr, "reserved");
        if !back && qty > free {
            return Err(format!("الكمية المتاحة للتحويل ({free}) أقل من المطلوب."));
        }
        if back && qty > gi(&pr, "damaged") {
            return Err(format!("كمية التوالف الحالية ({}) أقل من المطلوب إرجاعه.", gi(&pr, "damaged")));
        }
        let d = if back { qty } else { -qty };
        self.db.exec("UPDATE products SET stock=stock+?, damaged=damaged-? WHERE id=?", p![d, d, id])?;
        self.db.exec(
            &format!("INSERT INTO damaged_log(product_id,name,qty,dir,reason,user,at) VALUES(?,?,?,?,?,?,{NOW})"),
            p![id, gs(&pr, "name"), qty, if back { "restore" } else { "to_damaged" }, reason, u.name.clone()],
        )?;
        Ok(Value::Null)
    }

    // ---- الجرد ----
    pub(crate) fn stocktake(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["stocktake"])?;
        let dep = num(p, "dept")?;
        if !u.sees(dep) {
            return Err("القسم غير مسموح لك.".into());
        }
        Ok(Value::from(self.db.rows(&format!("{PRODUCT} AND p.is_balance=0 AND d.is_lines=0 AND p.department_id=? ORDER BY p.name"), p![dep])?))
    }

    pub(crate) fn stocktake_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["stocktake"])?;
        let dep = num(p, "dept")?;
        let d = self.dept(dep)?;
        if !u.sees(dep) || gi(&d, "is_lines") == 1 {
            return Err("يرجى اختيار قسم مسموح لك لإجراء الجرد.".into());
        }
        let mut counted: HashMap<i64, i64> = HashMap::new();
        for it in list(p, "items") {
            counted.insert(num(it, "id")?, ranged(it, "actual", 0, MAX_QTY, "العدد")?);
        }
        if counted.is_empty() {
            return Err("لم تجرد أي مادة بعد.".into());
        }
        let title = match text(p, "title") {
            t if t.is_empty() => format!("جرد {}", gs(&d, "name")),
            t => t,
        };
        let sheet = self.db.insert(
            &format!("INSERT INTO sheets(title,department_id,department,user,at,notes) VALUES(?,?,?,?,{NOW},?)"),
            p![title, dep, gs(&d, "name"), u.name.clone(), text(p, "notes")],
        )?;
        for r in self.db.rows("SELECT id,name,COALESCE(barcode,'') barcode,stock FROM products WHERE active=1 AND department_id=? AND is_balance=0 ORDER BY name", p![dep])? {
            let c = counted.get(&gi(&r, "id"));
            if c.is_none() && gi(&r, "stock") == 0 {
                continue;
            }
            self.db.exec(
                "INSERT INTO sheet_items(sheet_id,product_id,name,barcode,system,actual,counted) VALUES(?,?,?,?,?,?,?)",
                p![sheet, gi(&r, "id"), gs(&r, "name"), gs(&r, "barcode"), gi(&r, "stock"), c.copied().unwrap_or(0), c.is_some()],
            )?;
        }
        Ok(Value::from(sheet))
    }

    // ---- جرد الخطوط بالسيريال ----
    fn lines_dept(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["stocktake"])?;
        let d = self.dept(num(p, "dept")?)?;
        if gi(&d, "is_lines") != 1 || !u.sees(gi(&d, "id")) {
            return Err("يرجى اختيار قسم خطوط مسموح لك لإجراء الجرد.".into());
        }
        Ok(d)
    }

    /// السيريالات المفروض وجودها في القسم (المحجوز عند الكاشير يُميز بحالته)
    pub(crate) fn stocktake_lines(&self, u: &User, p: &Value) -> R<Value> {
        let d = self.lines_dept(u, p)?;
        Ok(Value::from(self.db.rows(
            "SELECT s.serial,s.product_id,s.status,p.name FROM serials s JOIN products p ON p.id=s.product_id
             WHERE p.department_id=? AND s.status IN ('in_stock','reserved') ORDER BY p.name,s.id",
            p![gi(&d, "id")],
        )?))
    }

    /// حالة سيريال مُسح: ok, sold, damaged, other (قسم آخر), unknown
    fn serial_state(&self, dep: i64, serial: &str) -> R<(String, String, &'static str)> {
        let r = self.db.one("SELECT s.serial,s.status,p.name,p.department_id FROM serials s JOIN products p ON p.id=s.product_id WHERE s.serial=?", p![serial])?;
        Ok(match r {
            None => (serial.to_string(), String::new(), "unknown"),
            Some(r) => {
                let st = match gs(&r, "status").as_str() {
                    _ if gi(&r, "department_id") != dep => "other",
                    "in_stock" | "reserved" => "ok",
                    "damaged" => "damaged",
                    _ => "sold",
                };
                (gs(&r, "serial"), gs(&r, "name"), st)
            }
        })
    }

    pub(crate) fn serials_lookup(&self, u: &User, p: &Value) -> R<Value> {
        let dep = gi(&self.lines_dept(u, p)?, "id");
        let mut out = Vec::new();
        for s in serial_list(p, "serials")? {
            let (serial, name, state) = self.serial_state(dep, &s)?;
            out.push(obj! {"serial" => serial, "name" => name, "state" => state});
        }
        Ok(Value::from(out))
    }

    /// يحفظ تقرير الجرد فقط ولا يغير المخزن. الحالات تُقرأ من قاعدة البيانات لحظة الحفظ.
    pub(crate) fn stocktake_lines_save(&self, u: &User, p: &Value) -> R<Value> {
        let d = self.lines_dept(u, p)?;
        let dep = gi(&d, "id");
        let scanned = serial_list(p, "serials")?;
        if scanned.is_empty() {
            return Err("لم تمسح أي سيريال بعد.".into());
        }
        // ما كان متوفراً لحظة مسحه ثم بيع قبل الحفظ لا يُعد خطأ
        let seen_ok: std::collections::HashSet<String> = list(p, "ok").iter().filter_map(|v| v.as_str()).map(|s| clean(s).to_lowercase()).collect();
        let mut keys = std::collections::HashSet::new();
        let mut rows: Vec<(String, String, &str)> = Vec::new();
        for s in &scanned {
            let (serial, name, mut state) = self.serial_state(dep, s)?;
            if state == "sold" && seen_ok.contains(&s.to_lowercase()) {
                state = "sold_after";
            }
            keys.insert(serial.to_lowercase());
            rows.push((name, serial, state));
        }
        for r in list(&obj! {"l" => self.stocktake_lines(u, p)?}, "l") {
            let serial = gs(r, "serial");
            if !keys.contains(&serial.to_lowercase()) {
                rows.push((gs(r, "name"), serial, if gs(r, "status") == "in_stock" { "missing" } else { "reserved" }));
            }
        }
        let title = match text(p, "title") {
            t if t.is_empty() => format!("جرد {}", gs(&d, "name")),
            t => t,
        };
        let sheet = self.db.insert(
            &format!("INSERT INTO sheets(title,department_id,department,user,at,notes,is_lines) VALUES(?,?,?,?,{NOW},?,1)"),
            p![title, dep, gs(&d, "name"), u.name.clone(), text(p, "notes")],
        )?;
        for (name, serial, state) in rows {
            self.db.exec("INSERT INTO sheet_serials(sheet_id,name,serial,state) VALUES(?,?,?,?)", p![sheet, name, serial, state])?;
        }
        Ok(Value::from(sheet))
    }

    pub(crate) fn sheets(&self, u: &User) -> R<Value> {
        u.need(&["stocktake"])?;
        Ok(Value::from(self.db.rows(
            &format!("SELECT s.*,CASE s.is_lines WHEN 1 THEN (SELECT COUNT(*) FROM sheet_serials i WHERE i.sheet_id=s.id) ELSE (SELECT COUNT(*) FROM sheet_items i WHERE i.sheet_id=s.id) END items FROM sheets s WHERE 1=1{} ORDER BY s.id DESC LIMIT 200", u.dept_sql("s.department_id")),
            p![],
        )?))
    }

    pub(crate) fn sheet(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["stocktake"])?;
        let mut s = self.db.one("SELECT * FROM sheets WHERE id=?", p![num(p, "id")?])?.ok_or("صفحة الجرد غير موجودة.")?;
        if !u.sees(gi(&s, "department_id")) {
            return Err("القسم غير مسموح لك.".into());
        }
        let items = self.db.rows("SELECT * FROM sheet_items WHERE sheet_id=? ORDER BY id", p![gi(&s, "id")])?;
        set(&mut s, "items", items);
        if gi(&s, "is_lines") == 1 {
            let l = self.db.rows("SELECT name,serial,state FROM sheet_serials WHERE sheet_id=? ORDER BY name,id", p![gi(&s, "id")])?;
            set(&mut s, "serials", l);
        }
        Ok(s)
    }

    /// يطبق فروقات المواد المعدودة على المخزن. الفرق نفسه يُضاف، فلا تضيع مبيعات حدثت بعد العد.
    pub(crate) fn sheet_apply(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["admin"])?;
        let s = self.sheet(&User { admin: true, ..u.clone() }, p)?;
        if !u.sees(gi(&s, "department_id")) {
            return Err("القسم غير مسموح لك.".into());
        }
        if gi(&s, "is_lines") == 1 {
            return Err("جرد الخطوط تقرير فقط. صحح السيريالات من «مخزن الخطوط».".into());
        }
        if has(&s, "applied_at") {
            return Err("طُبق هذا الجرد مسبقاً.".into());
        }
        let mut n = 0;
        for i in list(&s, "items") {
            let diff = gi(i, "actual") - gi(i, "system");
            if gi(i, "counted") == 0 || diff == 0 {
                continue;
            }
            if self.db.exec("UPDATE products SET stock=stock+? WHERE id=? AND active=1 AND stock+?>=reserved", p![diff, gi(i, "product_id"), diff])? == 0 {
                return Err(format!("تعذر تعديل ({}): الكمية الناتجة أقل من المحجوز عند الكاشير أو المادة محذوفة.", gs(i, "name")));
            }
            n += 1;
        }
        self.db.exec(&format!("UPDATE sheets SET applied_at={NOW}, applied_by=? WHERE id=?"), p![u.name.clone(), gi(&s, "id")])?;
        Ok(obj! {"changed" => n})
    }

    // ---- بطاقات الرصيد ----
    fn employees(&self, dep: i64) -> R<Vec<Value>> {
        self.db.rows(
            "SELECT u.id,u.name FROM users u WHERE u.active=1 AND u.deleted=0 AND (u.admin=1 OR ((','||u.perms||',') LIKE '%,sell,%'
               AND (NOT EXISTS(SELECT 1 FROM user_departments d WHERE d.user_id=u.id) OR EXISTS(SELECT 1 FROM user_departments d WHERE d.user_id=u.id AND d.department_id=?)))) ORDER BY u.name",
            p![dep],
        )
    }

    pub(crate) fn balances(&self, u: &User) -> R<Value> {
        u.need(&["balances"])?;
        let mut cards = self.db.rows(&format!("{PRODUCT} AND p.is_balance=1{} ORDER BY p.name", u.dept_sql("p.department_id")), p![])?;
        for c in cards.iter_mut() {
            let id = gi(c, "id");
            let sum = |what: &str, st: &str| format!("(SELECT COALESCE(SUM({what}),0) FROM sales s JOIN invoices i ON i.id=s.invoice_id WHERE s.product_id=w.product_id AND i.user_id=w.user_id AND i.status IN ({st}))");
            let ws = self.db.rows(
                &format!(
                    "SELECT w.user_id,u.name,w.balance,{} sold,{} profit,{} held FROM wallets w JOIN users u ON u.id=w.user_id WHERE w.product_id=? ORDER BY u.name",
                    sum("s.face", "'paid','debt'"), sum("s.price-s.face", "'paid','debt'"), sum("s.face", "'pending'")
                ),
                p![id],
            )?;
            for k in ["balance", "sold", "profit", "held"] {
                let t: i64 = ws.iter().map(|w| gi(w, k)).sum();
                set(c, k, t);
            }
            set(c, "wallets", ws);
            let e = self.employees(gi(c, "department_id"))?;
            set(c, "employees", e);
        }
        Ok(Value::from(cards))
    }

    pub(crate) fn balance_ledger(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["balances"])?;
        let id = num(p, "card")?;
        Ok(Value::from(self.db.rows(
            &format!(
                "SELECT l.*,p.name card,p.cur,COALESCE(x.name,'') user,COALESCE(i.number,'') number FROM ledger l JOIN products p ON p.id=l.product_id
                 LEFT JOIN users x ON x.id=l.user_id LEFT JOIN invoices i ON i.id=l.invoice_id WHERE (?=0 OR l.product_id=?){} ORDER BY l.id DESC LIMIT 150",
                u.dept_sql("p.department_id")
            ),
            p![id, id],
        )?))
    }

    /// يغير المخزون العام و/أو محفظة موظف ويسجل الحركة
    pub(crate) fn balance_move(&self, card: i64, user: i64, pool: i64, wallet: i64, kind: &str, inv: Value, note: &str, by: &str) -> R<()> {
        if pool != 0 && self.db.exec("UPDATE products SET pool=pool+? WHERE id=? AND pool+?>=0", p![pool, card, pool])? == 0 {
            return Err("المبلغ أكبر من الرصيد المتاح في المخزون.".into());
        }
        let mut after = Value::Null;
        if user > 0 {
            self.db.exec("INSERT OR IGNORE INTO wallets VALUES(?,?,0)", p![card, user])?;
            if self.db.exec("UPDATE wallets SET balance=balance+? WHERE product_id=? AND user_id=? AND balance+?>=0", p![wallet, card, user, wallet])? == 0 {
                return Err("المبلغ أكبر من رصيد محفظة الموظف.".into());
            }
            after = Value::from(self.db.int("SELECT balance FROM wallets WHERE product_id=? AND user_id=?", p![card, user])?);
        }
        let amount = if user > 0 { wallet.abs() } else { pool.abs() };
        let uid = if user > 0 { Value::from(user) } else { Value::Null };
        self.db.exec(
            &format!("INSERT INTO ledger(product_id,user_id,kind,amount,pool_after,wallet_after,invoice_id,note,by_name,at) VALUES(?,?,?,?,(SELECT pool FROM products WHERE id=?),?,?,?,?,{NOW})"),
            p![card, uid, kind, amount, card, after, inv, note, by],
        )?;
        Ok(())
    }

    pub(crate) fn balance_action(&self, u: &User, p: &Value) -> R<Value> {
        let what = text(p, "do");
        if what == "create" && u.can("admin") {
            // تُنشأ البطاقة أيضاً من صفحة إدارة المواد
        } else {
            u.need(&["balances"])?;
        }
        let note = text(p, "note");
        let markup = || -> R<(&'static str, i64)> {
            if text(p, "markup_type") == "fixed" {
                Ok(("fixed", money(p, "markup", "الربح")?))
            } else {
                // بالمئة من النسبة: 1050 = 10.5%
                Ok(("percent", ranged(p, "markup", 0, 10_000, "نسبة الربح (حتى 100%)")?))
            }
        };
        if what == "create" {
            let name = need_text(p, "name", "اسم البطاقة")?;
            let dep = num(p, "department_id")?;
            if gi(&self.dept(dep)?, "is_lines") == 1 || !u.sees(dep) {
                return Err("القسم غير مناسب لبطاقة الرصيد.".into());
            }
            let (t, m) = markup()?;
            let id = self.db.insert(
                &format!("INSERT INTO products(name,cur,department_id,is_balance,markup_type,markup,created_at) VALUES(?,?,?,1,?,?,{NOW})"),
                p![name, cur(p), dep, t, m],
            )?;
            let first = money(p, "amount", "الرصيد الابتدائي")?;
            if first > 0 {
                self.balance_move(id, 0, first, 0, "pool_add", Value::Null, "رصيد ابتدائي", &u.name)?;
            }
            return Ok(Value::from(id));
        }
        let c = self.product(num(p, "id")?)?;
        let id = gi(&c, "id");
        if gi(&c, "is_balance") != 1 || !u.sees(gi(&c, "department_id")) {
            return Err("البطاقة غير موجودة أو غير مسموحة لك.".into());
        }
        match what.as_str() {
            "topup" => {
                let a = ranged(p, "amount", 1, MAX_MONEY, "المبلغ")?;
                self.balance_move(id, 0, a, 0, "pool_add", Value::Null, &note, &u.name)?;
            }
            "allocate" | "withdraw" => {
                let a = ranged(p, "amount", 1, MAX_MONEY, "المبلغ")?;
                let uid = num(p, "user_id")?;
                let out = what == "withdraw";
                if out {
                    if self.db.int("SELECT COUNT(*) FROM wallets WHERE product_id=? AND user_id=?", p![id, uid])? == 0 {
                        return Err("لا توجد محفظة لهذا الموظف.".into());
                    }
                } else if !self.employees(gi(&c, "department_id"))?.iter().any(|e| gi(e, "id") == uid) {
                    return Err("هذا الموظف ليس من موظفي القسم (أضفه للقسم من صفحة حسابات الموظفين).".into());
                }
                let d = if out { -a } else { a };
                self.balance_move(id, uid, -d, d, &what, Value::Null, &note, &u.name)?;
            }
            "update" => {
                let (t, m) = markup()?;
                self.db.exec("UPDATE products SET name=?,markup_type=?,markup=? WHERE id=?", p![need_text(p, "name", "اسم البطاقة")?, t, m, id])?;
            }
            "delete" => {
                let held = self.db.int("SELECT COALESCE(SUM(balance),0) FROM wallets WHERE product_id=?", p![id])?;
                let pend = self.db.int("SELECT COUNT(*) FROM sales s JOIN invoices i ON i.id=s.invoice_id WHERE s.product_id=? AND i.status='pending'", p![id])?;
                if gi(&c, "pool") > 0 || held > 0 || pend > 0 {
                    return Err("لا يمكن حذف بطاقة ما زال فيها رصيد أو طلبات بانتظار الكاشير.".into());
                }
                self.db.exec("UPDATE products SET active=0 WHERE id=?", p![id])?;
            }
            _ => return Err("إجراء غير معروف.".into()),
        }
        Ok(Value::Null)
    }
}
