//! الدخول والمستخدمون والإعدادات والنسخ الاحتياطي.
use crate::db::{Db, R};
use crate::*;
use std::time::Duration;

/// إعدادات تُحفظ من صفحة الإعدادات
const KEYS: &[&str] = &["store_name", "store_sub", "store_phone", "store_address", "footer", "currency", "oversell"];

fn hash(pw: &str, salt: &str) -> String {
    let mut out = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(pw.as_bytes(), salt.as_bytes(), 210_000, &mut out);
    out.iter().map(|x| format!("{x:02x}")).collect()
}
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}
fn random<const N: usize>() -> R<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).map_err(|_| "تعذر توليد رقم عشوائي".to_string())?;
    Ok(b)
}
fn token() -> R<String> {
    Ok(random::<16>()?.iter().map(|x| format!("{x:02x}")).collect())
}
/// رمز سهل القراءة بلا أحرف متشابهة
fn readable_code() -> R<String> {
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let b = random::<12>()?;
    let s: Vec<String> = b.chunks(4).map(|c| c.iter().map(|x| A[(*x % 32) as usize] as char).collect()).collect();
    Ok(s.join("-"))
}
fn plain_code(s: &str) -> String {
    s.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}
/// كلمة المرور كما كُتبت، مع توحيد الأرقام العربية واللاتينية
fn password(p: &Value, k: &str) -> R<String> {
    let s = clean(p.get(k).and_then(|v| v.as_str()).unwrap_or(""));
    if s.chars().count() < 4 {
        return Err("كلمة المرور يجب ألا تقل عن 4 أحرف".into());
    }
    Ok(s)
}

impl App {
    pub(crate) fn boot(&self, token: &str) -> R<Value> {
        let mut out = obj! {"setup" => self.db.int("SELECT COUNT(*) FROM users", p![])? == 0};
        let mut settings = obj! {};
        for k in KEYS {
            set(&mut settings, k, self.setting(k)?);
        }
        set(&mut out, "settings", settings);
        let names = self.db.rows("SELECT name FROM users WHERE active=1 ORDER BY id", p![])?;
        set(&mut out, "names", names.iter().map(|r| Value::from(gs(r, "name"))).collect::<Vec<_>>());
        let perms: Vec<Value> = PERMS.iter().map(|x| obj! {"key" => x.0, "name" => x.1, "about" => x.2}).collect();
        set(&mut out, "perms", perms);
        if let Ok(u) = self.user(token) {
            let can: Vec<Value> = PERMS.iter().filter(|x| u.can(x.0)).map(|x| Value::from(x.0)).collect();
            set(&mut out, "user", obj! {"id" => u.id, "name" => u.name, "admin" => u.admin, "perms" => can});
        }
        Ok(out)
    }

    fn new_recovery(&self) -> R<String> {
        let (code, salt) = (readable_code()?, token()?);
        self.set_setting("recovery_hash", &hash(&plain_code(&code), &salt))?;
        self.set_setting("recovery_salt", &salt)?;
        Ok(code)
    }

    pub(crate) fn setup(&mut self, p: &Value) -> R<Value> {
        if self.db.int("SELECT COUNT(*) FROM users", p![])? > 0 {
            return Err("البرنامج مُعدّ مسبقاً".into());
        }
        let (store, name, pw, salt) = (need_text(p, "store", "اسم المحل")?, need_text(p, "name", "اسم المدير")?, password(p, "password")?, token()?);
        let id = self.db.insert("INSERT INTO users(name,salt,hash,admin) VALUES(?,?,?,1)", p![name, salt.clone(), hash(&pw, &salt)])?;
        for (k, v) in [("store_name", store.as_str()), ("currency", "د.ع"), ("footer", "شكراً لزيارتكم"), ("oversell", "0")] {
            self.set_setting(k, v)?;
        }
        let code = self.new_recovery()?;
        let t = token()?;
        self.sessions.insert(t.clone(), id);
        Ok(obj! {"token" => t, "code" => code})
    }

    fn lock_check(&self) -> R<()> {
        match self.fails.1 {
            Some(t) if t > Instant::now() => Err("محاولات كثيرة خاطئة. انتظر نصف دقيقة ثم حاول مجدداً.".into()),
            _ => Ok(()),
        }
    }
    fn failed(&mut self) {
        self.fails.0 += 1;
        if self.fails.0 >= 5 {
            self.fails = (0, Some(Instant::now() + Duration::from_secs(30)));
        }
    }

    pub(crate) fn login(&mut self, p: &Value) -> R<Value> {
        self.lock_check()?;
        let pw = clean(p.get("password").and_then(|v| v.as_str()).unwrap_or(""));
        let u = self.db.one("SELECT id,salt,hash FROM users WHERE name=? AND active=1", p![text(p, "name")])?;
        match u {
            Some(u) if same(&hash(&pw, &gs(&u, "salt")), &gs(&u, "hash")) => {
                self.fails = (0, None);
                let t = token()?;
                self.sessions.clear(); // حاسبة واحدة: مستخدم واحد في كل مرة
                self.sessions.insert(t.clone(), gi(&u, "id"));
                Ok(obj! {"token" => t})
            }
            _ => {
                self.failed();
                Err("الاسم أو كلمة المرور غير صحيحة".into())
            }
        }
    }

    /// رمز الاستعادة يعيّن كلمة مرور جديدة لأول مدير، ثم يتبدل
    pub(crate) fn recover(&mut self, p: &Value) -> R<Value> {
        self.lock_check()?;
        let pw = password(p, "password")?;
        let ok = same(&hash(&plain_code(&text(p, "code")), &self.setting("recovery_salt")?), &self.setting("recovery_hash")?);
        if !ok {
            self.failed();
            return Err("رمز الاستعادة غير صحيح".into());
        }
        let u = self.db.one("SELECT id,name FROM users WHERE admin=1 AND active=1 ORDER BY id LIMIT 1", p![])?.ok_or("لا يوجد مدير")?;
        let salt = token()?;
        self.db.exec("UPDATE users SET salt=?, hash=? WHERE id=?", p![salt.clone(), hash(&pw, &salt), gi(&u, "id")])?;
        let code = self.new_recovery()?;
        Ok(obj! {"code" => code, "name" => gs(&u, "name")})
    }

    pub(crate) fn password_change(&self, u: &User, p: &Value) -> R<Value> {
        let r = self.db.one("SELECT salt,hash FROM users WHERE id=?", p![u.id])?.ok_or("المستخدم غير موجود")?;
        let old = clean(p.get("old").and_then(|v| v.as_str()).unwrap_or(""));
        if !same(&hash(&old, &gs(&r, "salt")), &gs(&r, "hash")) {
            return Err("كلمة المرور الحالية غير صحيحة".into());
        }
        let (pw, salt) = (password(p, "password")?, token()?);
        self.db.exec("UPDATE users SET salt=?, hash=? WHERE id=?", p![salt.clone(), hash(&pw, &salt), u.id])?;
        Ok(Value::Null)
    }

    pub(crate) fn settings_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need_admin()?;
        need_text(p, "store_name", "اسم المحل")?;
        for k in KEYS {
            self.set_setting(k, &text(p, k))?;
        }
        Ok(Value::Null)
    }

    pub(crate) fn users(&self, u: &User) -> R<Value> {
        u.need_admin()?;
        Ok(self.db.rows("SELECT id,name,admin,perms,active FROM users ORDER BY active DESC, id", p![])?.into())
    }

    pub(crate) fn user_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need_admin()?;
        let (id, name) = (num(p, "id")?, need_text(p, "name", "اسم المستخدم")?);
        if self.db.int("SELECT COUNT(*) FROM users WHERE name=? AND id<>?", p![name.clone(), id])? > 0 {
            return Err("هذا الاسم مستخدم لحساب آخر".into());
        }
        let perms: Vec<&str> = list(p, "perms").iter().filter_map(|v| v.as_str()).filter(|k| PERMS.iter().any(|x| x.0 == *k)).collect();
        let (perms, admin, active) = (perms.join(","), flag(p, "admin"), flag(p, "active"));
        let id = if id == 0 {
            let (pw, salt) = (password(p, "password")?, token()?);
            self.db.insert("INSERT INTO users(name,salt,hash,admin,perms) VALUES(?,?,?,?,?)", p![name, salt.clone(), hash(&pw, &salt), admin, perms])?
        } else {
            if self.db.exec("UPDATE users SET name=?, admin=?, perms=?, active=? WHERE id=?", p![name, admin, perms, active, id])? == 0 {
                return Err("المستخدم غير موجود".into());
            }
            if !text(p, "password").is_empty() {
                let (pw, salt) = (password(p, "password")?, token()?);
                self.db.exec("UPDATE users SET salt=?, hash=? WHERE id=?", p![salt.clone(), hash(&pw, &salt), id])?;
            }
            id
        };
        if self.db.int("SELECT COUNT(*) FROM users WHERE admin=1 AND active=1", p![])? == 0 {
            return Err("يجب أن يبقى مدير واحد فعال على الأقل".into());
        }
        Ok(id.into())
    }

    // ---- النسخ الاحتياطي ----
    fn files(&self) -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = std::fs::read_dir(&self.backups)
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().to_string();
                        let size = e.metadata().ok()?.len();
                        (n.starts_with("kasher-") && n.ends_with(".db")).then_some((n, size))
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v
    }

    pub(crate) fn backup(&self, tag: &str) -> R<String> {
        std::fs::create_dir_all(&self.backups).map_err(|e| format!("تعذر إنشاء مجلد النسخ: {e}"))?;
        let stamp = self.now()?.replace(' ', "_").replace(':', "-");
        let mut name = format!("kasher-{stamp}-{tag}.db");
        let mut n = 1;
        while self.backups.join(&name).exists() {
            n += 1;
            name = format!("kasher-{stamp}-{tag}{n}.db");
        }
        self.db.exec("VACUUM INTO ?", p![self.backups.join(&name).to_string_lossy().to_string()])?;
        Ok(name)
    }

    /// نسخة واحدة يومياً عند أول دخول، مع الاحتفاظ بآخر 14 نسخة تلقائية
    pub(crate) fn auto_backup(&self) -> R<()> {
        let day = self.now()?[..10].to_string();
        if !self.files().iter().any(|(n, _)| n.contains(&day) && n.contains("-auto")) {
            self.backup("auto").map_err(|e| format!("لم تُؤخذ النسخة الاحتياطية اليومية. {e}"))?;
        }
        for (n, _) in self.files().iter().filter(|(n, _)| n.contains("-auto")).skip(14) {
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
            if ok != "ok" || !(1..=DB_VERSION).contains(&ver) || admins == 0 {
                return Err("ملف النسخة تالف أو لا يتوافق مع هذا البرنامج".into());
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
}
