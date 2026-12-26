//! المخزن، الأرقام التسلسلية، الشراء، الجرد، وأرصدة الموظفين.
use crate::db::R;
use crate::*;
use serde_json::Value;

const PRODUCT: &str = "SELECT p.id,p.name,p.barcode,p.department_id,p.kind,p.condition,p.cost,p.price,p.markup_type,p.markup,p.qty,p.min_qty,d.name department
  FROM products p LEFT JOIN departments d ON d.id=p.department_id";

impl App {
    fn hide_cost(&self, u: &User, rows: &mut [Value]) {
        if !u.can("cost") {
            for r in rows.iter_mut() {
                if let Some(m) = r.as_object_mut() {
                    m.remove("cost");
                }
            }
        }
    }

    pub(crate) fn product(&self, id: i64) -> R<Value> {
        self.db
            .one("SELECT * FROM products WHERE id=? AND active=1", p![id])?
            .ok_or_else(|| "المادة غير موجودة".to_string())
    }

    pub(crate) fn moved(&self, product: i64, delta: i64, kind: &str, rf: i64, user: i64, note: &str) -> R<()> {
        self.db.exec(
            &format!("INSERT INTO stock_moves(product_id,delta,kind,ref,user_id,note,at) VALUES(?,?,?,?,?,?,{NOW})"),
            p![product, delta, kind, opt_id(rf), user, note],
        )?;
        Ok(())
    }

    /// كمية المادة ذات الأرقام التسلسلية = عدد القطع المتوفرة فعلاً
    pub(crate) fn sync_serial(&self, product: i64) -> R<()> {
        self.db.exec(
            "UPDATE products SET qty=(SELECT COUNT(*) FROM serials WHERE product_id=? AND status='in_stock') WHERE id=?",
            p![product, product],
        )?;
        Ok(())
    }

    pub(crate) fn products(&self, u: &User, p: &Value) -> R<Value> {
        let q = text(p, "q").replace(['%', '_'], "");
        let like = format!("%{q}%");
        let dep = num(p, "department_id")?;
        let low = flag(p, "low") as i64;
        let mut rows = self.db.rows(
            &format!(
                "{PRODUCT} WHERE p.active=1 AND (?='' OR p.name LIKE ? OR p.barcode LIKE ?
                   OR EXISTS(SELECT 1 FROM serials s WHERE s.product_id=p.id AND s.status='in_stock' AND s.serial LIKE ?))
                 AND (?=0 OR p.department_id=?) AND (?=0 OR (p.kind<>'balance' AND p.qty<=p.min_qty))
                 ORDER BY p.name LIMIT 1000"
            ),
            p![q, like.clone(), like.clone(), like, dep, dep, low],
        )?;
        for r in rows.iter_mut() {
            if gs(r, "kind") == "balance" {
                let b = self.db.int("SELECT balance FROM wallets WHERE user_id=? AND product_id=?", p![u.id, gi(r, "id")])?;
                if let Some(m) = r.as_object_mut() {
                    m.insert("wallet".into(), Value::from(b));
                    if !u.can("wallets") && !u.can("products") {
                        m.remove("qty");
                    }
                }
            }
        }
        self.hide_cost(u, &mut rows);
        Ok(Value::from(rows))
    }

    fn code_free(&self, code: &str, product: i64) -> R<()> {
        if self.db.int("SELECT COUNT(*) FROM products WHERE barcode=? AND id<>?", p![code, product])? > 0 {
            return Err(format!("الباركود {code} مستعمل لمادة أخرى"));
        }
        if self.db.int("SELECT COUNT(*) FROM serials WHERE serial=?", p![code])? > 0 {
            return Err(format!("{code} مسجل كرقم تسلسلي لقطعة"));
        }
        Ok(())
    }

    pub(crate) fn product_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("products")?;
        self.product_store(u, p).map(Value::from)
    }

    fn product_store(&self, u: &User, p: &Value) -> R<i64> {
        let id = num(p, "id")?;
        let name = need_text(p, "name", "اسم المادة")?;
        let mut code = text(p, "barcode");
        if !code.is_empty() {
            self.code_free(&code, id)?;
        }
        let kind = match text(p, "kind").as_str() {
            "serial" => "serial",
            "balance" => "balance",
            _ => "normal",
        };
        let condition = if text(p, "condition") == "used" { "used" } else { "new" };
        let price = money(p, "price", "سعر البيع")?;
        let mtype = if text(p, "markup_type") == "fixed" { "fixed" } else { "percent" };
        let markup = ranged(p, "markup", 0, if mtype == "percent" { 1000 } else { MAX_MONEY }, "الربح")?;
        let min = ranged(p, "min_qty", 0, MAX_QTY, "حد التنبيه")?;
        let dep = opt_id(num(p, "department_id")?);
        if id > 0 {
            let old = self.product(id)?;
            if gs(&old, "kind") != kind {
                return Err("لا يمكن تغيير نوع المادة بعد إضافتها".into());
            }
            let cost = if u.can("cost") && has(p, "cost") { money(p, "cost", "سعر الكلفة")? } else { gi(&old, "cost") };
            let code = if code.is_empty() { Value::Null } else { Value::from(code) };
            self.db.exec(
                "UPDATE products SET name=?,barcode=?,department_id=?,condition=?,cost=?,price=?,markup_type=?,markup=?,min_qty=? WHERE id=?",
                p![name, code, dep, condition, cost, price, mtype, markup, min, id],
            )?;
            return Ok(id);
        }
        let cost = money(p, "cost", "سعر الكلفة")?;
        let qty = match kind {
            "serial" => 0,
            "balance" => money(p, "qty", "المبلغ")?,
            _ => ranged(p, "qty", 0, MAX_QTY, "الكمية")?,
        };
        let new = self.db.insert(
            "INSERT INTO products(name,barcode,department_id,kind,condition,cost,price,markup_type,markup,min_qty,qty) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            p![name, Value::Null, dep, kind, condition, cost, price, mtype, markup, min, qty],
        )?;
        if code.is_empty() && kind == "normal" {
            let mut n = new;
            code = ean13(n);
            while self.code_free(&code, new).is_err() {
                n += 1_000_000;
                code = ean13(n);
            }
        }
        if !code.is_empty() {
            self.db.exec("UPDATE products SET barcode=? WHERE id=?", p![code, new])?;
        }
        if qty > 0 {
            self.moved(new, qty, "initial", 0, u.id, "")?;
        }
        Ok(new)
    }

    pub(crate) fn product_archive(&self, u: &User, p: &Value) -> R<Value> {
        u.need("products")?;
        let id = num(p, "id")?;
        let pr = self.product(id)?;
        let held = self.db.int("SELECT COALESCE(SUM(balance),0) FROM wallets WHERE product_id=?", p![id])?;
        if gi(&pr, "qty") > 0 || held > 0 {
            return Err("في المادة كمية أو رصيد. صفّرها أولاً ثم احذفها.".into());
        }
        self.db.exec("UPDATE products SET active=0, barcode=NULL WHERE id=?", p![id])?;
        Ok(Value::Null)
    }

    pub(crate) fn stock_adjust(&self, u: &User, p: &Value) -> R<Value> {
        u.need("products")?;
        let id = num(p, "id")?;
        let pr = self.product(id)?;
        let kind = gs(&pr, "kind");
        if kind == "serial" {
            return Err("كمية هذه المادة تتغير بإضافة الأرقام أو حذفها".into());
        }
        let cap = if kind == "balance" { MAX_MONEY } else { MAX_QTY };
        let delta = ranged(p, "delta", -cap, cap, "الكمية")?;
        if delta == 0 {
            return Err("أدخل الكمية".into());
        }
        if gi(&pr, "qty") + delta < 0 {
            return Err("الكمية المتوفرة لا تكفي".into());
        }
        if delta > 0 && kind == "normal" && has(p, "cost") {
            self.average_cost(&pr, delta, money(p, "cost", "سعر الكلفة")?)?;
        }
        self.db.exec("UPDATE products SET qty=qty+? WHERE id=?", p![delta, id])?;
        self.moved(id, delta, "adjust", 0, u.id, &text(p, "note"))?;
        Ok(Value::Null)
    }

    fn average_cost(&self, pr: &Value, add: i64, cost: i64) -> R<()> {
        let q = gi(pr, "qty") as i128;
        let total = q * gi(pr, "cost") as i128 + add as i128 * cost as i128;
        let n = q + add as i128;
        let avg = ((total + n / 2) / n) as i64;
        self.db.exec("UPDATE products SET cost=? WHERE id=?", p![avg, gi(pr, "id")])?;
        Ok(())
    }

    pub(crate) fn stock_moves(&self, u: &User, p: &Value) -> R<Value> {
        u.need("products")?;
        Ok(Value::from(self.db.rows(
            "SELECT m.delta,m.kind,m.ref,m.note,m.at,u.name user FROM stock_moves m LEFT JOIN users u ON u.id=m.user_id
             WHERE m.product_id=? ORDER BY m.id DESC LIMIT 200",
            p![num(p, "id")?],
        )?))
    }

    // ---- الأرقام التسلسلية ----
    pub(crate) fn serials(&self, u: &User, p: &Value) -> R<Value> {
        let all = flag(p, "all") && u.can("products");
        let mut rows = self.db.rows(
            "SELECT s.id,s.serial,s.cost,s.price,s.status,s.added_at,i.invoice_id FROM serials s
             LEFT JOIN invoice_items i ON i.id=s.item_id
             WHERE s.product_id=? AND (?=1 OR s.status='in_stock') ORDER BY s.status='in_stock' DESC, s.id",
            p![num(p, "product_id")?, all],
        )?;
        self.hide_cost(u, &mut rows);
        Ok(Value::from(rows))
    }

    /// يضيف الأرقام ويعيد ما قُبل وما رُفض
    fn add_serials(&self, product: i64, codes: &[String], cost: i64, price: Value) -> R<(i64, Vec<Value>)> {
        let mut added = 0;
        let mut skipped = Vec::new();
        for c in codes {
            let c = c.trim();
            if c.is_empty() {
                continue;
            }
            if c.chars().count() > 80 || self.db.int("SELECT COUNT(*) FROM products WHERE barcode=?", p![c])? > 0 {
                skipped.push(Value::from(c));
                continue;
            }
            match self.db.one("SELECT id,status,product_id FROM serials WHERE serial=?", p![c])? {
                Some(r) if gs(&r, "status") == "in_stock" => skipped.push(Value::from(c)),
                Some(r) => {
                    // قطعة بيعت أو أُخرجت سابقاً وعادت للمحل
                    self.db.exec(
                        &format!("UPDATE serials SET product_id=?,cost=?,price=?,status='in_stock',item_id=NULL,added_at={NOW} WHERE id=?"),
                        p![product, cost, price.clone(), gi(&r, "id")],
                    )?;
                    added += 1;
                }
                None => {
                    self.db.exec(
                        &format!("INSERT INTO serials(product_id,serial,cost,price,added_at) VALUES(?,?,?,?,{NOW})"),
                        p![product, c, cost, price.clone()],
                    )?;
                    added += 1;
                }
            }
        }
        self.sync_serial(product)?;
        Ok((added, skipped))
    }

    pub(crate) fn serials_add(&self, u: &User, p: &Value) -> R<Value> {
        u.need("products")?;
        let id = num(p, "product_id")?;
        let pr = self.product(id)?;
        if gs(&pr, "kind") != "serial" {
            return Err("هذه المادة ليست من نوع الأرقام التسلسلية".into());
        }
        let cost = if has(p, "cost") { money(p, "cost", "سعر الكلفة")? } else { gi(&pr, "cost") };
        let price = if has(p, "price") { Value::from(money(p, "price", "سعر البيع")?) } else { Value::Null };
        let codes: Vec<String> = list(p, "serials").iter().filter_map(|v| v.as_str().map(String::from)).collect();
        let (n, skipped) = self.add_serials(id, &codes, cost, price)?;
        if n > 0 {
            self.moved(id, n, "serials", 0, u.id, "")?;
        }
        Ok(obj! {"added" => n, "skipped" => skipped})
    }

    pub(crate) fn serial_edit(&self, u: &User, p: &Value) -> R<Value> {
        u.need("products")?;
        let id = num(p, "id")?;
        let s = self
            .db
            .one("SELECT * FROM serials WHERE id=? AND status='in_stock'", p![id])?
            .ok_or("القطعة غير متوفرة في المخزن")?;
        if flag(p, "remove") {
            self.db.exec("UPDATE serials SET status='removed' WHERE id=?", p![id])?;
            self.sync_serial(gi(&s, "product_id"))?;
            self.moved(gi(&s, "product_id"), -1, "adjust", 0, u.id, &gs(&s, "serial"))?;
        } else {
            let price = if has(p, "price") { Value::from(money(p, "price", "سعر البيع")?) } else { Value::Null };
            self.db.exec("UPDATE serials SET price=? WHERE id=?", p![price, id])?;
        }
        Ok(Value::Null)
    }

    /// بحث فوري لقارئ الباركود: مادة أو قطعة برقمها
    pub(crate) fn lookup(&self, u: &User, p: &Value) -> R<Value> {
        let code = text(p, "code");
        let ser = self.db.one("SELECT id,product_id,serial,price,status FROM serials WHERE serial=?", p![code.clone()])?;
        let pid = match &ser {
            Some(s) if gs(s, "status") == "in_stock" => gi(s, "product_id"),
            Some(_) => return Err(format!("القطعة {code} مباعة أو خارج المخزن")),
            None => self.db.int("SELECT id FROM products WHERE barcode=? AND active=1", p![code.clone()])?,
        };
        if pid == 0 {
            return Err(format!("لا توجد مادة بالباركود {code}"));
        }
        let mut rows = self.db.rows(&format!("{PRODUCT} WHERE p.id=? AND p.active=1"), p![pid])?;
        self.hide_cost(u, &mut rows);
        let mut pr = rows.into_iter().next().ok_or("المادة غير موجودة")?;
        if gs(&pr, "kind") == "balance" {
            let b = self.db.int("SELECT balance FROM wallets WHERE user_id=? AND product_id=?", p![u.id, pid])?;
            if let Some(m) = pr.as_object_mut() {
                m.insert("wallet".into(), Value::from(b));
                m.remove("qty");
            }
        }
        Ok(obj! {"product" => pr, "serial" => ser.unwrap_or(Value::Null)})
    }

    // ---- الشراء ----
    pub(crate) fn purchase_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("purchase")?;
        let items = list(p, "items");
        if items.is_empty() {
            return Err("أضف مادة واحدة على الأقل".into());
        }
        let pid = self.db.insert(
            &format!("INSERT INTO purchases(seller_name,seller_phone,note,total,user_id,at) VALUES(?,?,?,0,?,{NOW})"),
            p![text(p, "seller_name"), text(p, "seller_phone"), text(p, "note"), u.id],
        )?;
        let mut total: i64 = 0;
        for it in items {
            let cost = money(it, "cost", "سعر الشراء")?;
            let id = match it.get("new") {
                Some(n) if n.is_object() => {
                    let mut n = n.clone();
                    if let Some(m) = n.as_object_mut() {
                        m.remove("id");
                        m.insert("qty".into(), Value::from(0));
                        m.insert("cost".into(), Value::from(cost));
                    }
                    if gs(&n, "kind") == "balance" {
                        return Err("بطاقات الرصيد تضاف من المخزن".into());
                    }
                    self.product_store(u, &n)?
                }
                _ => num(it, "product_id")?,
            };
            let pr = self.product(id)?;
            let qty = match gs(&pr, "kind").as_str() {
                "balance" => return Err("بطاقات الرصيد تضاف من المخزن".into()),
                "serial" => {
                    let codes: Vec<String> = list(it, "serials")
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if codes.is_empty() {
                        return Err(format!("أدخل الأرقام التسلسلية للمادة: {}", gs(&pr, "name")));
                    }
                    let (n, skipped) = self.add_serials(id, &codes, cost, Value::Null)?;
                    if let Some(x) = skipped.first() {
                        return Err(format!("الرقم {} موجود في المخزن أو مكرر", x.as_str().unwrap_or("")));
                    }
                    self.db.exec("UPDATE products SET cost=? WHERE id=?", p![cost, id])?;
                    n
                }
                _ => {
                    let q = ranged(it, "qty", 1, MAX_QTY, "الكمية")?;
                    self.average_cost(&pr, q, cost)?;
                    self.db.exec("UPDATE products SET qty=qty+? WHERE id=?", p![q, id])?;
                    q
                }
            };
            total = cost.checked_mul(qty).and_then(|x| x.checked_add(total)).filter(|x| *x <= MAX_MONEY).ok_or("المبلغ كبير جداً")?;
            let ser: Vec<&str> = list(it, "serials").iter().filter_map(|v| v.as_str()).collect();
            self.db.exec(
                "INSERT INTO purchase_items(purchase_id,product_id,name,serials,qty,cost) VALUES(?,?,?,?,?,?)",
                p![pid, id, gs(&pr, "name"), ser.join("، "), qty, cost],
            )?;
            self.moved(id, qty, "purchase", pid, u.id, "")?;
        }
        self.db.exec("UPDATE purchases SET total=? WHERE id=?", p![total, pid])?;
        Ok(obj! {"id" => pid, "total" => total})
    }

    pub(crate) fn purchases(&self, u: &User, p: &Value) -> R<Value> {
        u.need("purchase")?;
        let mut rows = self.db.rows(
            "SELECT p.*,u.name user FROM purchases p JOIN users u ON u.id=p.user_id
             WHERE (?=0 OR p.id=?) ORDER BY p.id DESC LIMIT 200",
            p![num(p, "id")?, num(p, "id")?],
        )?;
        for r in rows.iter_mut() {
            let items = self.db.rows("SELECT name,serials,qty,cost FROM purchase_items WHERE purchase_id=?", p![gi(r, "id")])?;
            if let Some(m) = r.as_object_mut() {
                m.insert("items".into(), Value::from(items));
            }
        }
        Ok(Value::from(rows))
    }

    // ---- الجرد ----
    pub(crate) fn stocktake_open(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stocktake")?;
        let dep = num(p, "department_id")?;
        let id = self.db.int("SELECT id FROM stocktakes WHERE department_id=? AND status='open'", p![dep])?;
        let id = if id > 0 {
            id
        } else {
            if self.db.int("SELECT COUNT(*) FROM departments WHERE id=? AND active=1", p![dep])? == 0 {
                return Err("اختر القسم".into());
            }
            self.db.insert(&format!("INSERT INTO stocktakes(department_id,user_id,started_at) VALUES(?,?,{NOW})"), p![dep, u.id])?
        };
        self.stocktake(id)
    }

    fn open_take(&self, id: i64) -> R<Value> {
        self.db.one("SELECT * FROM stocktakes WHERE id=? AND status='open'", p![id])?.ok_or_else(|| "الجرد مغلق".to_string())
    }

    fn stocktake(&self, id: i64) -> R<Value> {
        let t = self
            .db
            .one(
                "SELECT t.*,d.name department,u.name user FROM stocktakes t JOIN departments d ON d.id=t.department_id JOIN users u ON u.id=t.user_id WHERE t.id=?",
                p![id],
            )?
            .ok_or("الجرد غير موجود")?;
        let open = gs(&t, "status") == "open";
        let items = self.db.rows(
            if open {
                "SELECT p.id,p.name,p.barcode,p.kind,p.qty expected,c.counted FROM products p
                 LEFT JOIN stocktake_counts c ON c.product_id=p.id AND c.stocktake_id=?
                 WHERE p.department_id=? AND p.active=1 AND p.kind<>'balance' ORDER BY p.name"
            } else {
                "SELECT p.id,p.name,p.barcode,p.kind,c.expected,c.counted FROM stocktake_counts c JOIN products p ON p.id=c.product_id
                 WHERE c.stocktake_id=? AND ?>0 ORDER BY p.name"
            },
            p![id, gi(&t, "department_id")],
        )?;
        let mut t = t;
        if let Some(m) = t.as_object_mut() {
            m.insert("items".into(), Value::from(items));
        }
        Ok(t)
    }

    pub(crate) fn stocktake_get(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stocktake")?;
        self.stocktake(num(p, "id")?)
    }

    fn count(&self, take: i64, product: i64, add: Option<i64>, set: i64) -> R<()> {
        self.db.exec(
            "INSERT INTO stocktake_counts(stocktake_id,product_id,counted) VALUES(?,?,?)
             ON CONFLICT(stocktake_id,product_id) DO UPDATE SET counted=CASE WHEN ?=1 THEN counted+excluded.counted ELSE excluded.counted END",
            p![take, product, add.unwrap_or(set), add.is_some()],
        )?;
        Ok(())
    }

    pub(crate) fn stocktake_scan(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stocktake")?;
        let id = num(p, "id")?;
        let t = self.open_take(id)?;
        let code = text(p, "code");
        let ser = self.db.one("SELECT * FROM serials WHERE serial=?", p![code.clone()])?;
        let pid = match &ser {
            Some(s) => gi(s, "product_id"),
            None => self.db.int("SELECT id FROM products WHERE barcode=? AND active=1", p![code.clone()])?,
        };
        if pid == 0 {
            return Err(format!("لا توجد مادة بالباركود {code}"));
        }
        let pr = self.product(pid)?;
        if gi(&pr, "department_id") != gi(&t, "department_id") {
            return Err(format!("{} ليست من هذا القسم", gs(&pr, "name")));
        }
        if let Some(s) = &ser {
            if gs(s, "status") != "in_stock" {
                return Err(format!("{code} مسجل خارج المخزن"));
            }
            let n = self.db.exec("INSERT OR IGNORE INTO stocktake_serials VALUES(?,?)", p![id, gi(s, "id")])?;
            if n == 0 {
                return Err(format!("{code} معدود مسبقاً"));
            }
        } else if gs(&pr, "kind") == "serial" {
            return Err("امسح الرقم التسلسلي للقطعة نفسها".into());
        }
        self.count(id, pid, Some(1), 0)?;
        Ok(obj! {"product_id" => pid, "name" => gs(&pr, "name")})
    }

    pub(crate) fn stocktake_set(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stocktake")?;
        let id = num(p, "id")?;
        let t = self.open_take(id)?;
        let pr = self.product(num(p, "product_id")?)?;
        if gs(&pr, "kind") != "normal" || gi(&pr, "department_id") != gi(&t, "department_id") {
            return Err("هذه المادة تُعد بمسح أرقامها".into());
        }
        if has(p, "counted") {
            self.count(id, gi(&pr, "id"), None, ranged(p, "counted", 0, MAX_QTY, "العدد")?)?;
        } else {
            self.db.exec("DELETE FROM stocktake_counts WHERE stocktake_id=? AND product_id=?", p![id, gi(&pr, "id")])?;
        }
        Ok(Value::Null)
    }

    /// apply=true يطبق الفروقات على المواد المعدودة فقط؛ غير المعدودة لا تتغير
    pub(crate) fn stocktake_close(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stocktake")?;
        let id = num(p, "id")?;
        self.open_take(id)?;
        let apply = flag(p, "apply");
        let mut changed = 0;
        if apply {
            let rows = self.db.rows(
                "SELECT c.product_id,c.counted,p.qty,p.kind FROM stocktake_counts c JOIN products p ON p.id=c.product_id WHERE c.stocktake_id=?",
                p![id],
            )?;
            for r in rows {
                let pid = gi(&r, "product_id");
                let before = gi(&r, "qty");
                self.db.exec("UPDATE stocktake_counts SET expected=? WHERE stocktake_id=? AND product_id=?", p![before, id, pid])?;
                let after = if gs(&r, "kind") == "serial" {
                    self.db.exec(
                        "UPDATE serials SET status='missing' WHERE product_id=? AND status='in_stock'
                         AND id NOT IN (SELECT serial_id FROM stocktake_serials WHERE stocktake_id=?)",
                        p![pid, id],
                    )?;
                    self.sync_serial(pid)?;
                    self.db.int("SELECT qty FROM products WHERE id=?", p![pid])?
                } else {
                    self.db.exec("UPDATE products SET qty=? WHERE id=?", p![gi(&r, "counted"), pid])?;
                    gi(&r, "counted")
                };
                if after != before {
                    changed += 1;
                    self.moved(pid, after - before, "stocktake", id, u.id, "")?;
                }
            }
        }
        self.db.exec(
            &format!("UPDATE stocktakes SET status=?, closed_at={NOW} WHERE id=?"),
            p![if apply { "applied" } else { "discarded" }, id],
        )?;
        Ok(obj! {"changed" => changed})
    }

    pub(crate) fn stocktakes(&self, u: &User) -> R<Value> {
        u.need("stocktake")?;
        Ok(Value::from(self.db.rows(
            "SELECT t.id,t.status,t.started_at,t.closed_at,t.department_id,d.name department,u.name user,
               (SELECT COUNT(*) FROM stocktake_counts c WHERE c.stocktake_id=t.id) counted,
               (SELECT COUNT(*) FROM stocktake_counts c WHERE c.stocktake_id=t.id AND c.expected<>c.counted) diff
             FROM stocktakes t JOIN departments d ON d.id=t.department_id JOIN users u ON u.id=t.user_id ORDER BY t.id DESC LIMIT 50",
            p![],
        )?))
    }

    // ---- أرصدة الموظفين ----
    pub(crate) fn wallets(&self, u: &User) -> R<Value> {
        u.need("wallets")?;
        let mut cards = self.db.rows(
            "SELECT id,name,qty pool,markup_type,markup FROM products WHERE kind='balance' AND active=1 ORDER BY name",
            p![],
        )?;
        for c in cards.iter_mut() {
            let staff = self.db.rows(
                "SELECT u.id,u.name,d.name department,COALESCE(w.balance,0) balance FROM users u
                 LEFT JOIN departments d ON d.id=u.department_id
                 LEFT JOIN wallets w ON w.user_id=u.id AND w.product_id=?
                 WHERE (u.active=1 OR COALESCE(w.balance,0)>0) AND (?=1 OR u.department_id=?) ORDER BY u.name",
                p![gi(c, "id"), u.admin, u.department_id],
            )?;
            if let Some(m) = c.as_object_mut() {
                m.insert("staff".into(), Value::from(staff));
            }
        }
        Ok(Value::from(cards))
    }

    /// يغير رصيد الموظف؛ يفشل إن لم يكفِ
    pub(crate) fn wallet_add(&self, user: i64, product: i64, delta: i64, kind: &str, rf: i64, note: &str, by: i64) -> R<()> {
        self.db.exec("INSERT OR IGNORE INTO wallets(user_id,product_id,balance) VALUES(?,?,0)", p![user, product])?;
        let n = self.db.exec(
            "UPDATE wallets SET balance=balance+? WHERE user_id=? AND product_id=? AND balance+?>=0",
            p![delta, user, product, delta],
        )?;
        if n == 0 {
            return Err("رصيد الموظف لا يكفي".into());
        }
        self.db.exec(
            &format!("INSERT INTO wallet_moves(user_id,product_id,delta,kind,ref,note,by_id,at) VALUES(?,?,?,?,?,?,?,{NOW})"),
            p![user, product, delta, kind, opt_id(rf), note, by],
        )?;
        Ok(())
    }

    pub(crate) fn wallet_allocate(&self, u: &User, p: &Value) -> R<Value> {
        u.need("wallets")?;
        let pid = num(p, "product_id")?;
        let uid = num(p, "user_id")?;
        let amount = ranged(p, "amount", -MAX_MONEY, MAX_MONEY, "المبلغ")?;
        if amount == 0 {
            return Err("أدخل المبلغ".into());
        }
        let pr = self.product(pid)?;
        if gs(&pr, "kind") != "balance" {
            return Err("المادة ليست بطاقة رصيد".into());
        }
        let t = self.db.one("SELECT department_id FROM users WHERE id=?", p![uid])?.ok_or("الموظف غير موجود")?;
        if !u.admin && (u.department_id == 0 || gi(&t, "department_id") != u.department_id) {
            return Err("يمكنك التوزيع على موظفي قسمك فقط".into());
        }
        if gi(&pr, "qty") < amount {
            return Err("المبلغ أكبر من رصيد البطاقة غير الموزع".into());
        }
        self.db.exec("UPDATE products SET qty=qty-? WHERE id=?", p![amount, pid])?;
        let kind = if amount > 0 { "allocate" } else { "withdraw" };
        self.wallet_add(uid, pid, amount, kind, 0, &text(p, "note"), u.id)?;
        self.moved(pid, -amount, kind, uid, u.id, "")?;
        Ok(Value::Null)
    }

    pub(crate) fn wallet_moves(&self, u: &User, p: &Value) -> R<Value> {
        let uid = if u.can("wallets") && num(p, "user_id")? > 0 { num(p, "user_id")? } else { u.id };
        if uid != u.id && !u.admin {
            let d = self.db.int("SELECT COALESCE(department_id,0) FROM users WHERE id=?", p![uid])?;
            if d != u.department_id || d == 0 {
                return Err("هذا الموظف ليس من قسمك".into());
            }
        }
        Ok(Value::from(self.db.rows(
            "SELECT m.delta,m.kind,m.ref,m.note,m.at,b.name by_name,p.name card FROM wallet_moves m
             JOIN users b ON b.id=m.by_id JOIN products p ON p.id=m.product_id WHERE m.user_id=? AND (?=0 OR m.product_id=?)
             ORDER BY m.id DESC LIMIT 200",
            p![uid, num(p, "product_id")?, num(p, "product_id")?],
        )?))
    }
}

/// باركود داخلي بصيغة EAN-13 يبدأ بـ 20 (نطاق مخصص للمحلات)
fn ean13(id: i64) -> String {
    let base = format!("20{:010}", id % 10_000_000_000);
    let sum: u32 = base.bytes().enumerate().map(|(i, b)| (b - b'0') as u32 * if i % 2 == 0 { 1 } else { 3 }).sum();
    format!("{base}{}", (10 - sum % 10) % 10)
}
