//! الإعداد الأول، الدخول، الموظفون، الإعدادات، النسخ الاحتياطي.
use crate::db::{Db, R};
use crate::*;
use serde_json::Value;

const SETTING_KEYS: &[&str] = &[
    "shop_name", "shop_phone", "shop_address", "currency", "logo", "footer", "receipt_mode",
    "receipt_printer", "receipt_width", "auto_print", "open_drawer", "invoice_paper",
];

fn random_hex(n: usize) -> R<String> {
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
    if pw.chars().count() < 6 {
        return Err("كلمة المرور 6 أحرف أو أرقام على الأقل".into());
    }
    Ok(())
}

impl App {
    fn ready(&self) -> R<bool> {
        Ok(self.db.int("SELECT COUNT(*) FROM users", p![])? > 0)
    }

    fn public_settings(&self) -> R<Value> {
        let mut m = serde_json::Map::new();
        for k in SETTING_KEYS {
            m.insert(k.to_string(), Value::from(self.setting(k)?));
        }
        m.insert("decimals".into(), Value::from(self.setting("decimals")?.parse::<i64>().unwrap_or(0)));
        Ok(Value::Object(m))
    }

    pub(crate) fn boot(&self) -> R<Value> {
        let me = if self.user_id.is_some() { self.me().unwrap_or(Value::Null) } else { Value::Null };
        let perms: Vec<Value> = PERMS.iter().map(|(k, n)| obj! {"key" => *k, "name" => *n}).collect();
        Ok(obj! {"ready" => self.ready()?, "settings" => self.public_settings()?, "me" => me, "perms" => perms})
    }

    pub(crate) fn me(&self) -> R<Value> {
        let u = self.user()?;
        let perms: Vec<Value> =
            PERMS.iter().filter(|(k, _)| u.can(k)).map(|(k, _)| Value::from(*k)).collect();
        Ok(obj! {"id" => u.id, "name" => u.name.clone(), "admin" => u.admin, "perms" => perms, "department_id" => u.department_id})
    }

    pub(crate) fn setup(&mut self, p: &Value) -> R<Value> {
        if self.ready()? {
            return Err("تم إعداد البرنامج مسبقاً".into());
        }
        let shop = need_text(p, "shop_name", "اسم المحل")?;
        let name = need_text(p, "name", "اسم المدير")?;
        let username = need_text(p, "username", "اسم المستخدم")?;
        let pw = raw(p, "password");
        check_password(&pw)?;
        let currency = need_text(p, "currency", "العملة")?;
        let decimals = ranged(p, "decimals", 0, 3, "عدد الكسور")?;
        self.set_setting("shop_name", &shop)?;
        self.set_setting("shop_phone", &text(p, "shop_phone"))?;
        self.set_setting("shop_address", &text(p, "shop_address"))?;
        self.set_setting("logo", &text(p, "logo"))?;
        self.set_setting("currency", &currency)?;
        self.set_setting("decimals", &decimals.to_string())?;
        self.set_setting("receipt_mode", "dialog")?;
        self.set_setting("receipt_width", "80")?;
        self.set_setting("auto_print", "1")?;
        self.set_setting("invoice_paper", "A5")?;
        self.set_setting("footer", "شكراً لزيارتكم")?;
        self.db.exec("INSERT INTO departments(name) VALUES('عام')", p![])?;
        let salt = random_hex(16)?;
        let h = hash(&pw, &salt);
        let id = self.db.insert(
            "INSERT INTO users(username,name,salt,hash,admin) VALUES(?,?,?,?,1)",
            p![username, name, salt, h],
        )?;
        let code = self.new_recovery()?;
        self.logged_in(id);
        Ok(obj! {"recovery" => code})
    }

    fn new_recovery(&self) -> R<String> {
        let code = random_hex(8)?.to_uppercase();
        let salt = random_hex(16)?;
        self.set_setting("recovery_hash", &hash(&code, &salt))?;
        self.set_setting("recovery_salt", &salt)?;
        Ok(code.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join("-"))
    }

    pub(crate) fn login(&mut self, p: &Value) -> R<Value> {
        self.lock_check()?;
        let row = self.db.one(
            "SELECT id,salt,hash FROM users WHERE username=? AND active=1",
            p![text(p, "username")],
        )?;
        let pw = raw(p, "password");
        let ok = match &row {
            Some(r) => same(&hash(&pw, &gs(r, "salt")), &gs(r, "hash")),
            None => {
                hash(&pw, "x");
                false
            }
        };
        if !ok {
            self.failed();
            return Err("اسم المستخدم أو كلمة المرور غير صحيحة".into());
        }
        self.logged_in(gi(&row.unwrap_or(Value::Null), "id"));
        self.me()
    }

    /// إعادة تعيين كلمة مرور المدير برمز الاستعادة
    pub(crate) fn recover(&mut self, p: &Value) -> R<Value> {
        self.lock_check()?;
        let code: String = text(p, "code").to_uppercase().chars().filter(|c| c.is_ascii_hexdigit()).collect();
        let h = self.setting("recovery_hash")?;
        if h.is_empty() || !same(&hash(&code, &self.setting("recovery_salt")?), &h) {
            self.failed();
            return Err("رمز الاستعادة غير صحيح".into());
        }
        let pw = raw(p, "password");
        check_password(&pw)?;
        let u = self
            .db
            .one("SELECT id,username FROM users WHERE admin=1 AND active=1 ORDER BY id LIMIT 1", p![])?
            .ok_or("لا يوجد مدير فعال")?;
        self.set_password(gi(&u, "id"), &pw)?;
        let next = self.new_recovery()?;
        Ok(obj! {"username" => gs(&u, "username"), "recovery" => next})
    }

    fn set_password(&self, id: i64, pw: &str) -> R<()> {
        check_password(pw)?;
        let salt = random_hex(16)?;
        self.db.exec("UPDATE users SET salt=?, hash=? WHERE id=?", p![salt.clone(), hash(pw, &salt), id])?;
        Ok(())
    }

    pub(crate) fn password_change(&mut self, u: &User, p: &Value) -> R<Value> {
        self.lock_check()?;
        let r = self.db.one("SELECT salt,hash FROM users WHERE id=?", p![u.id])?.unwrap_or(Value::Null);
        if !same(&hash(&raw(p, "old"), &gs(&r, "salt")), &gs(&r, "hash")) {
            self.failed();
            return Err("كلمة المرور الحالية غير صحيحة".into());
        }
        self.set_password(u.id, &raw(p, "password"))?;
        Ok(Value::Null)
    }

    pub(crate) fn settings_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("settings")?;
        for k in SETTING_KEYS {
            if let Some(v) = p.get(*k).and_then(|v| v.as_str()) {
                if v.len() > 700_000 {
                    return Err("الصورة كبيرة جداً".into());
                }
                if (*k == "shop_name" || *k == "currency") && v.trim().is_empty() {
                    return Err("اسم المحل والعملة مطلوبان".into());
                }
                self.set_setting(k, v.trim())?;
            }
        }
        self.public_settings()
    }

    // ---- الموظفون والأقسام ----
    pub(crate) fn users_list(&self, u: &User) -> R<Value> {
        u.need("users")?;
        Ok(Value::from(self.db.rows(
            "SELECT u.id,u.username,u.name,u.admin,u.perms,u.department_id,u.active,d.name department
             FROM users u LEFT JOIN departments d ON d.id=u.department_id ORDER BY u.active DESC,u.id",
            p![],
        )?))
    }

    pub(crate) fn user_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("users")?;
        let id = num(p, "id")?;
        let name = need_text(p, "name", "اسم الموظف")?;
        let username = need_text(p, "username", "اسم المستخدم")?;
        let admin = flag(p, "admin");
        let active = !has(p, "active") || flag(p, "active");
        let mut perms: Vec<String> = Vec::new();
        for v in list(p, "perms") {
            let k = v.as_str().unwrap_or("");
            if PERMS.iter().any(|(x, _)| *x == k) {
                perms.push(k.to_string());
            }
        }
        let old = if id > 0 {
            Some(self.db.one("SELECT admin,perms,active FROM users WHERE id=?", p![id])?.ok_or("الموظف غير موجود")?)
        } else {
            None
        };
        if !u.admin {
            let target_admin = old.as_ref().map(|o| gi(o, "admin") == 1).unwrap_or(false);
            if admin || target_admin {
                return Err("حسابات المدير يعدلها المدير فقط".into());
            }
            let old_perms = old.as_ref().map(|o| gs(o, "perms")).unwrap_or_default();
            // لا يمنح أحدٌ صلاحية لا يملكها، ولا يستولي على حساب صلاحياته أعلى منه
            if perms.iter().any(|k| !u.can(k)) || old_perms.split(',').any(|k| !k.is_empty() && !u.can(k)) {
                return Err("لا يمكنك إدارة صلاحيات لا تملكها".into());
            }
        }
        if self.db.int("SELECT COUNT(*) FROM users WHERE username=? AND id<>?", p![username.clone(), id])? > 0 {
            return Err("اسم المستخدم مستعمل".into());
        }
        let dep = opt_id(num(p, "department_id")?);
        let pw = raw(p, "password");
        let perms = perms.join(",");
        let new_id = if id > 0 {
            self.db.exec(
                "UPDATE users SET name=?,username=?,admin=?,perms=?,department_id=?,active=? WHERE id=?",
                p![name, username, admin, perms, dep, active, id],
            )?;
            if !pw.is_empty() {
                self.set_password(id, &pw)?;
            }
            id
        } else {
            check_password(&pw)?;
            let salt = random_hex(16)?;
            let h = hash(&pw, &salt);
            self.db.insert(
                "INSERT INTO users(name,username,admin,perms,department_id,active,salt,hash) VALUES(?,?,?,?,?,?,?,?)",
                p![name, username, admin, perms, dep, active, salt, h],
            )?
        };
        if self.db.int("SELECT COUNT(*) FROM users WHERE admin=1 AND active=1", p![])? == 0 {
            return Err("يجب أن يبقى مدير واحد فعال على الأقل".into());
        }
        Ok(Value::from(new_id))
    }

    pub(crate) fn departments(&self) -> R<Value> {
        Ok(Value::from(self.db.rows(
            "SELECT d.id,d.name,(SELECT COUNT(*) FROM products p WHERE p.department_id=d.id AND p.active=1) products
             FROM departments d WHERE d.active=1 ORDER BY d.id",
            p![],
        )?))
    }

    pub(crate) fn department_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("users")?;
        let id = num(p, "id")?;
        if flag(p, "remove") {
            if self.db.int("SELECT COUNT(*) FROM products WHERE department_id=? AND active=1", p![id])? > 0 {
                return Err("انقل مواد القسم أولاً ثم احذفه".into());
            }
            self.db.exec("UPDATE departments SET active=0, name=name||' #'||id WHERE id=?", p![id])?;
            self.db.exec("UPDATE users SET department_id=NULL WHERE department_id=?", p![id])?;
            return Ok(Value::Null);
        }
        let name = need_text(p, "name", "اسم القسم")?;
        if self.db.int("SELECT COUNT(*) FROM departments WHERE name=? AND id<>?", p![name.clone(), id])? > 0 {
            return Err("يوجد قسم بهذا الاسم".into());
        }
        if id > 0 {
            self.db.exec("UPDATE departments SET name=? WHERE id=?", p![name, id])?;
            Ok(Value::from(id))
        } else {
            Ok(Value::from(self.db.insert("INSERT INTO departments(name) VALUES(?)", p![name])?))
        }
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
        let stamp = gs(
            &self.db.one("SELECT strftime('%Y-%m-%d_%H-%M-%S','now','localtime') t", p![])?.unwrap_or(Value::Null),
            "t",
        );
        let mut name = format!("mizan-{stamp}-{tag}.db");
        let mut n = 1;
        while self.backups.join(&name).exists() {
            n += 1;
            name = format!("mizan-{stamp}-{tag}{n}.db");
        }
        let target = self.backups.join(&name).to_string_lossy().to_string();
        self.db.exec("VACUUM INTO ?", p![target])?;
        Ok(name)
    }

    /// نسخة واحدة يومياً عند أول دخول، مع الاحتفاظ بآخر 30 نسخة تلقائية
    pub(crate) fn auto_backup(&self) -> R<()> {
        let day = gs(&self.db.one("SELECT date('now','localtime') t", p![])?.unwrap_or(Value::Null), "t");
        let files = self.files();
        if !files.iter().any(|(n, _)| n.contains(&day) && n.contains("-auto")) {
            self.backup("auto")?;
        }
        for (n, _) in self.files().iter().filter(|(n, _)| n.contains("-auto")).skip(30) {
            let _ = std::fs::remove_file(self.backups.join(n));
        }
        Ok(())
    }

    pub(crate) fn backup_list(&self, u: &User) -> R<Value> {
        u.need("settings")?;
        let v: Vec<Value> =
            self.files().into_iter().map(|(n, s)| obj! {"file" => n, "size" => s as i64}).collect();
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
            let users = t.int("SELECT COUNT(*) FROM users WHERE admin=1 AND active=1", p![]).unwrap_or(0);
            if ok != "ok" || users == 0 {
                return Err("ملف النسخة تالف أو غير صالح".into());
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
        self.user_id = None;
        Ok(Value::Null)
    }
}
