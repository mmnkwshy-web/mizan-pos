//! الإعداد الأول، الدخول، الحسابات، الأقسام، الإعدادات، النسخ الاحتياطي.
use crate::*;

const SETTING_KEYS: &[&str] = &[
    "store_name", "store_subtitle", "store_phone", "store_address", "footer_note", "logo", "currency", "usd_rate",
];

pub(crate) fn random_hex(n: usize) -> R<String> {
    let mut b = vec![0u8; n];
    getrandom::getrandom(&mut b).map_err(|_| "تعذر توليد رقم عشوائي".to_string())?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}
fn hash(pw: &str, salt: &str) -> String {
    let mut out = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(pw.as_bytes(), salt.as_bytes(), 210_000, &mut out);
    out.iter().map(|x| format!("{x:02x}")).collect()
}
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}
fn raw(p: &Value, k: &str) -> String {
    p.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}
fn check_password(pw: &str) -> R<()> {
    if pw.chars().count() < 4 {
        return Err("كلمة المرور يجب ألا تقل عن 4 أحرف".into());
    }
    Ok(())
}
/// رمز سهل القراءة بلا أحرف متشابهة
pub(crate) fn readable_code() -> R<String> {
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut b = [0u8; 16];
    getrandom::getrandom(&mut b).map_err(|_| "تعذر توليد رقم عشوائي".to_string())?;
    let s: Vec<String> = b.chunks(4).map(|c| c.iter().map(|x| A[(*x % 32) as usize] as char).collect()).collect();
    Ok(s.join("-"))
}
pub(crate) fn plain_code(s: &str) -> String {
    s.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

impl App {
    fn ready(&self) -> R<bool> {
        Ok(self.db.int("SELECT COUNT(*) FROM users", p![])? > 0)
    }

    fn public_settings(&self) -> R<Value> {
        let mut o = obj! {"decimals" => self.setting("decimals")?.parse::<i64>().unwrap_or(0)};
        for k in SETTING_KEYS {
            set(&mut o, k, self.setting(k)?);
        }
        Ok(o)
    }

    pub(crate) fn boot(&self, token: &str) -> R<Value> {
        let me = match self.user(token) {
            Ok(u) => self.me(&u),
            Err(_) => Value::Null,
        };
        let perms: Vec<Value> = PERMS.iter().map(|(k, n, d, g)| obj! {"key" => *k, "name" => *n, "desc" => *d, "group" => *g}).collect();
        Ok(obj! {"ready" => self.ready()?, "settings" => self.public_settings()?, "me" => me, "perms" => perms})
    }

    pub(crate) fn me(&self, u: &User) -> Value {
        let perms: Vec<Value> = PERMS.iter().filter(|x| u.can(x.0)).map(|x| Value::from(x.0)).collect();
        obj! {"id" => u.id, "name" => u.name.clone(), "admin" => u.admin, "perms" => perms}
    }

    fn start_session(&mut self, id: i64) -> R<Value> {
        let token = random_hex(24)?;
        self.sessions.insert(token.clone(), id);
        let u = self.load_user(id)?;
        let mut me = self.me(&u);
        set(&mut me, "token", token);
        Ok(me)
    }

    pub(crate) fn setup(&mut self, p: &Value) -> R<Value> {
        if self.ready()? {
            return Err("تم إعداد البرنامج مسبقاً".into());
        }
        let store = need_text(p, "store_name", "اسم المتجر")?;
        let name = need_text(p, "name", "اسم المدير")?;
        let username = need_text(p, "username", "اسم المستخدم")?;
        let pw = raw(p, "password");
        check_password(&pw)?;
        let currency = need_text(p, "currency", "العملة")?;
        let decimals = ranged(p, "decimals", 0, 3, "عدد الكسور")?;
        for (k, v) in [
            ("store_name", store),
            ("store_phone", text(p, "store_phone")),
            ("store_address", text(p, "store_address")),
            ("logo", raw(p, "logo")),
            ("currency", currency),
            ("decimals", decimals.to_string()),
            ("footer_note", "شكراً لتسوقكم معنا — يرجى الاحتفاظ بالوصل للمراجعة".into()),
            ("usd_rate", "0".into()),
            ("lan", "0".into()),
            ("pair_code", readable_code()?),
            ("server_id", random_hex(8)?),
        ] {
            self.set_setting(k, &v)?;
        }
        self.db.exec("INSERT INTO departments(name) VALUES('قسم عام')", p![])?;
        let salt = random_hex(16)?;
        let h = hash(&pw, &salt);
        let id = self.db.insert("INSERT INTO users(username,name,salt,hash,admin) VALUES(?,?,?,?,1)", p![username, name, salt, h])?;
        let code = self.new_recovery()?;
        let mut me = self.start_session(id)?;
        set(&mut me, "recovery", code);
        Ok(me)
    }

    fn new_recovery(&self) -> R<String> {
        let code = readable_code()?;
        let salt = random_hex(16)?;
        self.set_setting("recovery_hash", &hash(&plain_code(&code), &salt))?;
        self.set_setting("recovery_salt", &salt)?;
        Ok(code)
    }

    pub(crate) fn login(&mut self, p: &Value) -> R<Value> {
        let name = text(p, "username").to_lowercase();
        self.lock_check(&name)?;
        let row = self.db.one("SELECT id,salt,hash,active FROM users WHERE username=? AND deleted=0", p![name.clone()])?;
        let pw = raw(p, "password");
        let ok = match &row {
            Some(r) => same(&hash(&pw, &gs(r, "salt")), &gs(r, "hash")),
            None => {
                hash(&pw, "x");
                false
            }
        };
        if !ok {
            self.failed(&name);
            return Err("اسم المستخدم أو كلمة المرور غير صحيحة!".into());
        }
        let row = row.unwrap_or(Value::Null);
        if gi(&row, "active") == 0 {
            return Err("هذا الحساب معطّل. يرجى مراجعة المدير.".into());
        }
        self.fails.remove(&name);
        self.start_session(gi(&row, "id"))
    }

    /// إعادة تعيين كلمة مرور المدير برمز الاستعادة
    pub(crate) fn recover(&mut self, p: &Value) -> R<Value> {
        self.lock_check("#recover")?;
        let h = self.setting("recovery_hash")?;
        if h.is_empty() || !same(&hash(&plain_code(&text(p, "code")), &self.setting("recovery_salt")?), &h) {
            self.failed("#recover");
            return Err("رمز الاستعادة غير صحيح".into());
        }
        let u = self.db.one("SELECT id,username FROM users WHERE admin=1 AND deleted=0 ORDER BY id LIMIT 1", p![])?.ok_or("لا يوجد مدير")?;
        self.set_password(gi(&u, "id"), &raw(p, "password"))?;
        self.db.exec("UPDATE users SET active=1 WHERE id=?", p![gi(&u, "id")])?;
        Ok(obj! {"username" => gs(&u, "username"), "recovery" => self.new_recovery()?})
    }

    fn set_password(&mut self, id: i64, pw: &str) -> R<()> {
        check_password(pw)?;
        let salt = random_hex(16)?;
        self.db.exec("UPDATE users SET salt=?, hash=? WHERE id=?", p![salt.clone(), hash(pw, &salt), id])?;
        Ok(())
    }

    pub(crate) fn password_change(&mut self, u: &User, p: &Value) -> R<Value> {
        let who = format!("#{}", u.id);
        self.lock_check(&who)?;
        let r = self.db.one("SELECT salt,hash FROM users WHERE id=?", p![u.id])?.unwrap_or(Value::Null);
        if !same(&hash(&raw(p, "old"), &gs(&r, "salt")), &gs(&r, "hash")) {
            self.failed(&who);
            return Err("كلمة المرور الحالية غير صحيحة".into());
        }
        self.set_password(u.id, &raw(p, "password"))?;
        Ok(Value::Null)
    }

    pub(crate) fn settings_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["invoice_settings"])?;
        for k in SETTING_KEYS {
            if let Some(v) = p.get(*k).and_then(|v| v.as_str()) {
                if v.len() > 700_000 {
                    return Err("الصورة كبيرة جداً".into());
                }
                if matches!(*k, "store_name" | "currency") && v.trim().is_empty() {
                    return Err("اسم المتجر والعملة مطلوبان".into());
                }
                if *k == "usd_rate" {
                    u.need_admin()?;
                    if !v.parse::<i64>().map(|x| (0..=MAX_MONEY).contains(&x)).unwrap_or(false) {
                        return Err("سعر الصرف غير صحيح".into());
                    }
                }
                self.set_setting(k, v.trim())?;
            }
        }
        self.public_settings()
    }

    // ---- الشبكة ----
    pub(crate) fn network(&self, u: &User) -> R<Value> {
        u.need_admin()?;
        Ok(obj! {"on" => self.setting("lan")? == "1", "code" => self.setting("pair_code")?, "ip" => net::lan_ip()})
    }
    pub(crate) fn network_save(&mut self, u: &User, p: &Value) -> R<Value> {
        u.need_admin()?;
        if has(p, "on") {
            self.set_setting("lan", if flag(p, "on") { "1" } else { "0" })?;
        }
        if flag(p, "new_code") {
            self.set_setting("pair_code", &readable_code()?)?;
        }
        self.network(u)
    }

    // ---- الحسابات ----
    pub(crate) fn accounts(&self, u: &User) -> R<Value> {
        u.need_admin()?;
        let mut rows = self.db.rows("SELECT id,username,name,admin,perms,active FROM users WHERE deleted=0 ORDER BY id DESC", p![])?;
        for r in rows.iter_mut() {
            let d = self.db.rows("SELECT department_id d FROM user_departments WHERE user_id=?", p![gi(r, "id")])?;
            let d: Vec<Value> = d.iter().map(|x| Value::from(gi(x, "d"))).collect();
            set(r, "depts", d);
        }
        Ok(Value::from(rows))
    }

    pub(crate) fn account_save(&mut self, u: &User, p: &Value) -> R<Value> {
        u.need_admin()?;
        let id = num(p, "id")?;
        let name = need_text(p, "name", "الاسم الكامل")?;
        let username = need_text(p, "username", "اسم المستخدم")?.to_lowercase();
        if username.contains(char::is_whitespace) {
            return Err("اسم المستخدم يجب ألا يحتوي على مسافات".into());
        }
        if self.db.int("SELECT COUNT(*) FROM users WHERE username=? AND id<>?", p![username.clone(), id])? > 0 {
            return Err("اسم المستخدم مستخدم لحساب آخر!".into());
        }
        let perms: Vec<&str> =
            list(p, "perms").iter().filter_map(|v| v.as_str()).filter(|k| PERMS.iter().any(|x| x.0 == *k)).collect();
        let perms = perms.join(",");
        let pw = raw(p, "password");
        let id = if id > 0 {
            // نوع الحساب (مدير أو موظف) لا يتغير بعد إنشائه
            if self.db.exec("UPDATE users SET name=?,username=?,perms=? WHERE id=? AND deleted=0", p![name, username, perms, id])? == 0 {
                return Err("الحساب غير موجود".into());
            }
            if !pw.is_empty() {
                self.set_password(id, &pw)?;
                if id != u.id {
                    self.sessions.retain(|_, x| *x != id);
                }
            }
            id
        } else {
            check_password(&pw)?;
            let salt = random_hex(16)?;
            let h = hash(&pw, &salt);
            self.db.insert(
                "INSERT INTO users(name,username,perms,admin,salt,hash) VALUES(?,?,?,?,?,?)",
                p![name, username, perms, flag(p, "admin"), salt, h],
            )?
        };
        self.db.exec("DELETE FROM user_departments WHERE user_id=?", p![id])?;
        for d in list(p, "depts") {
            self.db.exec(
                "INSERT OR IGNORE INTO user_departments SELECT ?,id FROM departments WHERE id=?",
                p![id, d.as_i64().unwrap_or(0)],
            )?;
        }
        Ok(Value::from(id))
    }

    pub(crate) fn account_state(&mut self, u: &User, p: &Value) -> R<Value> {
        u.need_admin()?;
        let id = num(p, "id")?;
        if id == u.id {
            return Err("لا يمكنك تعطيل أو حذف حسابك الشخصي أثناء الدخول به!".into());
        }
        if flag(p, "delete") {
            if self.db.int("SELECT COALESCE(SUM(balance),0) FROM wallets WHERE user_id=?", p![id])? > 0 {
                return Err("في محفظة هذا الموظف رصيد. اسحبه من صفحة الأرصدة أولاً.".into());
            }
            self.db.exec("UPDATE users SET deleted=1, active=0, username=username||'#'||id WHERE id=?", p![id])?;
            self.db.exec("DELETE FROM user_departments WHERE user_id=?", p![id])?;
        } else {
            self.db.exec("UPDATE users SET active=1-active WHERE id=?", p![id])?;
        }
        self.sessions.retain(|_, x| *x != id);
        Ok(Value::Null)
    }

    // ---- الأقسام ----
    pub(crate) fn departments(&self, u: &User, p: &Value) -> R<Value> {
        let own = if flag(p, "all") { String::new() } else { u.dept_sql("d.id") };
        Ok(Value::from(self.db.rows(
            &format!("SELECT d.id,d.name,d.is_lines,(SELECT COUNT(*) FROM products p WHERE p.department_id=d.id AND p.active=1) products FROM departments d WHERE 1=1{own} ORDER BY d.id"),
            p![],
        )?))
    }

    pub(crate) fn department_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need(&["departments"])?;
        let id = num(p, "id")?;
        match text(p, "do").as_str() {
            "lines" => {
                let d = self.dept(id)?;
                if gi(&d, "is_lines") == 1 {
                    if self.db.int("SELECT COUNT(*) FROM serials s JOIN products p ON p.id=s.product_id WHERE p.department_id=?", p![id])? > 0 {
                        return Err("لا يمكن إلغاء نوع «الخطوط» لقسم فيه سيريالات مسجلة.".into());
                    }
                } else if self.db.int("SELECT COUNT(*) FROM products WHERE department_id=? AND active=1 AND (is_balance=1 OR stock>0 OR damaged>0)", p![id])? > 0 {
                    return Err("لا يمكن تحويل القسم إلى «خطوط» وفيه مواد لها مخزون أو بطاقات رصيد.".into());
                }
                self.db.exec("UPDATE departments SET is_lines=1-is_lines WHERE id=?", p![id])?;
            }
            "delete" => {
                let d = self.dept(id)?;
                if self.db.int("SELECT COUNT(*) FROM departments", p![])? <= 1 {
                    return Err("يجب الإبقاء على قسم واحد على الأقل.".into());
                }
                let used = self.db.int("SELECT COUNT(*) FROM products WHERE department_id=? AND active=1", p![id])?;
                if gi(&d, "is_lines") == 1 && used > 0 {
                    return Err("لا يمكن حذف قسم الخطوط وفيه مواد. احذف مواده أولاً.".into());
                }
                let to = self.db.int("SELECT id FROM departments WHERE id<>? AND is_lines=? ORDER BY id LIMIT 1", p![id, gi(&d, "is_lines")])?;
                let any = self.db.int("SELECT COUNT(*) FROM products WHERE department_id=?", p![id])?;
                if any > 0 {
                    let to = if to > 0 { to } else { self.db.int("SELECT id FROM departments WHERE id<>? ORDER BY id LIMIT 1", p![id])? };
                    if used > 0 && gi(&self.dept(to)?, "is_lines") == 1 {
                        return Err("أنشئ قسماً عادياً آخر لنقل المواد إليه أولاً.".into());
                    }
                    self.db.exec("UPDATE products SET department_id=? WHERE department_id=?", p![to, id])?;
                }
                self.db.exec("DELETE FROM user_departments WHERE department_id=?", p![id])?;
                self.db.exec("DELETE FROM departments WHERE id=?", p![id])?;
            }
            _ => {
                let name = need_text(p, "name", "اسم القسم")?;
                if self.db.int("SELECT COUNT(*) FROM departments WHERE name=? AND id<>?", p![name.clone(), id])? > 0 {
                    return Err("اسم القسم موجود مسبقاً!".into());
                }
                if id > 0 {
                    self.db.exec("UPDATE departments SET name=? WHERE id=?", p![name, id])?;
                } else {
                    return Ok(Value::from(self.db.insert("INSERT INTO departments(name,is_lines) VALUES(?,?)", p![name, flag(p, "is_lines")])?));
                }
            }
        }
        Ok(Value::Null)
    }
    pub(crate) fn dept(&self, id: i64) -> R<Value> {
        self.db.one("SELECT * FROM departments WHERE id=?", p![id])?.ok_or_else(|| "اختر القسم".to_string())
    }

    // ---- النسخ الاحتياطي ----
    fn files(&self) -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = std::fs::read_dir(&self.backups)
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().to_string();
                        let size = e.metadata().ok()?.len();
                        (n.starts_with("mizan-") && n.ends_with(".db")).then_some((n, size))
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v
    }

    pub(crate) fn backup(&self, tag: &str) -> R<String> {
        std::fs::create_dir_all(&self.backups).map_err(|e| format!("تعذر إنشاء مجلد النسخ: {e}"))?;
        let stamp = self.scalar("strftime('%Y-%m-%d_%H-%M-%S','now','localtime')")?;
        let mut name = format!("mizan-{stamp}-{tag}.db");
        let mut n = 1;
        while self.backups.join(&name).exists() {
            n += 1;
            name = format!("mizan-{stamp}-{tag}{n}.db");
        }
        self.db.exec("VACUUM INTO ?", p![self.backups.join(&name).to_string_lossy().to_string()])?;
        Ok(name)
    }

    /// نسخة واحدة يومياً عند أول دخول، مع الاحتفاظ بآخر 30 نسخة تلقائية
    pub(crate) fn auto_backup(&self) -> R<()> {
        let day = self.scalar(TODAY)?;
        if !self.files().iter().any(|(n, _)| n.contains(&day) && n.contains("-auto")) {
            self.backup("auto")?;
        }
        for (n, _) in self.files().iter().filter(|(n, _)| n.contains("-auto")).skip(30) {
            let _ = std::fs::remove_file(self.backups.join(n));
        }
        Ok(())
    }

    pub(crate) fn backup_list(&self, u: &User) -> R<Value> {
        u.need_admin()?;
        let v: Vec<Value> = self.files().into_iter().map(|(n, s)| obj! {"file" => n, "size" => s as i64}).collect();
        Ok(obj! {"dir" => self.backups.to_string_lossy().to_string(), "files" => v})
    }

    pub(crate) fn restore(&mut self, file: &str) -> R<Value> {
        if !self.files().iter().any(|(n, _)| n == file) {
            return Err("النسخة غير موجودة".into());
        }
        let src = self.backups.join(file);
        {
            let t = Db::open(&src)?;
            let ok = t.one("PRAGMA integrity_check", p![])?.map(|r| gs(&r, "integrity_check")).unwrap_or_default();
            let ver = t.int("PRAGMA user_version", p![])?;
            let admins = t.int("SELECT COUNT(*) FROM users WHERE admin=1", p![]).unwrap_or(0);
            if ok != "ok" || !(2..=DB_VERSION).contains(&ver) || admins == 0 {
                return Err("ملف النسخة تالف أو من إصدار قديم لا يتوافق مع هذا البرنامج".into());
            }
        }
        self.backup("before-restore")?;
        self.db.batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        self.db = Db::memory()?; // إغلاق الملف الحالي
        let side = |ext: &str| PathBuf::from(format!("{}{ext}", self.path.to_string_lossy()));
        let tmp = side(".new");
        let copied = std::fs::copy(&src, &tmp).and_then(|_| {
            let _ = std::fs::remove_file(side("-wal"));
            let _ = std::fs::remove_file(side("-shm"));
            std::fs::rename(&tmp, &self.path)
        });
        self.db = Db::open(&self.path)?;
        self.init()?;
        copied.map_err(|e| format!("تعذرت الاستعادة: {e}"))?;
        self.sessions.clear();
        Ok(Value::Null)
    }

    /// تصفير السجلات والمواد مع الإبقاء على المدراء والإعدادات، بعد أخذ نسخة
    pub(crate) fn reset(&mut self, p: &Value) -> R<Value> {
        if text(p, "word") != "RESET" {
            return Err("اكتب كلمة RESET بشكل صحيح لتأكيد التصفير الكامل".into());
        }
        self.backup("before-reset")?;
        let r = self.db.batch(
            "BEGIN IMMEDIATE;
             DELETE FROM sales; DELETE FROM invoices; DELETE FROM returns; DELETE FROM serials; DELETE FROM debts; DELETE FROM debt_payments;
             DELETE FROM purchase_items; DELETE FROM purchases; DELETE FROM shifts; DELETE FROM damaged_log; DELETE FROM sheet_items; DELETE FROM sheet_serials; DELETE FROM sheets;
             DELETE FROM archive_items; DELETE FROM archives;
             DELETE FROM wallets; DELETE FROM ledger; DELETE FROM product_images; DELETE FROM product_prices; DELETE FROM products;
             DELETE FROM user_departments; DELETE FROM users WHERE admin=0; DELETE FROM departments; INSERT INTO departments(name) VALUES('قسم عام'); COMMIT;",
        );
        if r.is_err() {
            let _ = self.db.batch("ROLLBACK");
        }
        r.map(|_| Value::Null)
    }
}
