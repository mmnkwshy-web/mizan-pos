//! نواة نظام الكاشير. لا تعتمد على الواجهة: كل عملية تمر من `App::call`.
#[macro_use]
pub mod db;
mod admin;
mod debts;
mod stock;
mod trade;

use db::{Db, R};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// المفتاح، الاسم، الوصف. البيع متاح لكل مستخدم.
pub const PERMS: &[(&str, &str, &str)] = &[
    ("sales", "سجل البيع", "عرض الفواتير السابقة وإعادة طباعتها والإرجاع منها"),
    ("stock", "المخزن", "إضافة المواد وتعديلها وحذفها وطباعة الباركود"),
    ("buy", "الشراء", "تسجيل الشراء وعرض سجل الشراء"),
    ("debts", "المديونون", "عرض الديون وتسجيل التسديد وتعديل حساب المديون أو حذفه"),
];

pub(crate) const DB_VERSION: i64 = 2;
pub(crate) const MAX_MONEY: i64 = 1_000_000_000_000;
pub(crate) const MAX_QTY: i64 = 1_000_000;
/// عدد الصفوف في كل صفحة من الجداول
pub(crate) const PAGE: i64 = 50;

#[derive(Clone)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub admin: bool,
    pub perms: Vec<String>,
}
impl User {
    pub fn can(&self, perm: &str) -> bool {
        self.admin || self.perms.iter().any(|x| x == perm)
    }
    pub fn need(&self, perm: &str) -> R<()> {
        if self.can(perm) {
            Ok(())
        } else {
            Err("ليست لديك صلاحية لهذه العملية".into())
        }
    }
    pub fn need_admin(&self) -> R<()> {
        if self.admin {
            Ok(())
        } else {
            Err("هذه الصفحة للمدير فقط".into())
        }
    }
}

pub struct App {
    pub db: Db,
    pub(crate) path: PathBuf,
    pub(crate) backups: PathBuf,
    pub(crate) sessions: HashMap<String, i64>,
    pub(crate) fails: (u32, Option<Instant>),
}

// ---- قراءة المدخلات ----
/// الأرقام العربية إلى لاتينية وحذف محارف التحكم التي ترسلها بعض أجهزة السكنر
pub(crate) fn clean(s: &str) -> String {
    let out: String = s
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '\u{0660}'..='\u{0669}' => char::from(b'0' + (c as u32 - 0x0660) as u8),
            '\u{06F0}'..='\u{06F9}' => char::from(b'0' + (c as u32 - 0x06F0) as u8),
            _ => c,
        })
        .collect();
    out.trim().to_string()
}
/// توحيد الكتابة للبحث: أ/إ/آ = ا، ة = ه، ى = ي، بلا تشكيل ولا فرق بين الأحرف الكبيرة والصغيرة
pub(crate) fn norm(s: &str) -> String {
    let s: String = clean(s)
        .chars()
        .filter(|c| !matches!(c, '\u{064B}'..='\u{0652}' | '\u{0640}' | '%' | '_'))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ة' => 'ه',
            'ى' | 'ی' => 'ي',
            'ک' | 'گ' => 'ك',
            _ => c,
        })
        .collect();
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}
/// شرط بحث: كل كلمة يجب أن توجد في أي مكان من العمود
pub(crate) fn words(q: &str, col: &str, args: &mut Vec<Value>) -> String {
    let mut sql = String::new();
    for w in norm(q).split(' ').filter(|w| !w.is_empty()).take(8) {
        sql.push_str(&format!(" AND {col} LIKE ?"));
        args.push(Value::from(format!("%{w}%")));
    }
    sql
}
pub(crate) fn text(p: &Value, k: &str) -> String {
    let s = p.get(k).and_then(|v| v.as_str()).unwrap_or("").trim();
    s.chars().take(300).collect()
}
pub(crate) fn need_text(p: &Value, k: &str, label: &str) -> R<String> {
    let s = text(p, k);
    if s.is_empty() {
        return Err(format!("أدخل {label}"));
    }
    Ok(s)
}
pub(crate) fn num(p: &Value, k: &str) -> R<i64> {
    match p.get(k) {
        None | Some(Value::Null) => Ok(0),
        Some(v) => v.as_i64().ok_or_else(|| "رقم غير صالح".to_string()),
    }
}
pub(crate) fn ranged(p: &Value, k: &str, min: i64, max: i64, label: &str) -> R<i64> {
    let v = num(p, k)?;
    if v < min || v > max {
        return Err(format!("{label} غير صحيح"));
    }
    Ok(v)
}
pub(crate) fn flag(p: &Value, k: &str) -> bool {
    p.get(k).and_then(|v| v.as_bool()).unwrap_or(false)
}
pub(crate) fn list<'a>(p: &'a Value, k: &str) -> &'a [Value] {
    p.get(k).and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[])
}
pub(crate) fn gi(row: &Value, k: &str) -> i64 {
    row.get(k).and_then(|v| v.as_i64()).unwrap_or(0)
}
pub(crate) fn gs(row: &Value, k: &str) -> String {
    row.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}
pub(crate) fn set(row: &mut Value, k: &str, v: impl Into<Value>) {
    if let Some(m) = row.as_object_mut() {
        m.insert(k.to_string(), v.into());
    }
}
fn day_ok(d: &str) -> bool {
    d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}
/// شرط الفترة من/إلى على عمود التاريخ
pub(crate) fn period(p: &Value, col: &str, args: &mut Vec<Value>) -> String {
    let mut sql = String::new();
    let (from, to) = (text(p, "from"), text(p, "to"));
    if day_ok(&from) {
        sql.push_str(&format!(" AND {col}>=?"));
        args.push(from.into());
    }
    if day_ok(&to) {
        sql.push_str(&format!(" AND {col}<date(?,'+1 day')"));
        args.push(to.into());
    }
    sql
}

impl App {
    pub fn open(path: &Path, backups: &Path) -> R<App> {
        let app = App { db: Db::open(path)?, path: path.into(), backups: backups.into(), sessions: HashMap::new(), fails: (0, None) };
        app.init()?;
        Ok(app)
    }

    pub(crate) fn init(&self) -> R<()> {
        self.db.batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA cache_size=-65536;")?;
        let ver = self.db.int("PRAGMA user_version", p![])?;
        if ver > DB_VERSION {
            return Err("قاعدة البيانات من إصدار أحدث من هذا البرنامج. حدّث البرنامج أولاً.".into());
        }
        // الترقية من 1 إلى 2 (الخصم): نسخة احتياطية أولاً، ثم تُنفذ كلها أو لا يُنفذ منها شيء
        let upgrade = if ver == 1 {
            self.backup("before-update")?;
            "ALTER TABLE sales ADD COLUMN discount INTEGER NOT NULL DEFAULT 0;"
        } else {
            ""
        };
        let r = self.db.batch(&format!("BEGIN IMMEDIATE; {upgrade} {} PRAGMA user_version={DB_VERSION}; COMMIT;", include_str!("schema.sql")));
        if r.is_err() {
            let _ = self.db.batch("ROLLBACK");
        }
        r
    }

    pub(crate) fn user(&self, token: &str) -> R<User> {
        let id = *self.sessions.get(token).ok_or("سجّل الدخول أولاً")?;
        let u = self.db.one("SELECT * FROM users WHERE id=? AND active=1", p![id])?.ok_or("سجّل الدخول أولاً")?;
        Ok(User {
            id,
            name: gs(&u, "name"),
            admin: gi(&u, "admin") == 1,
            perms: gs(&u, "perms").split(',').filter(|s| !s.is_empty()).map(String::from).collect(),
        })
    }
    pub(crate) fn setting(&self, k: &str) -> R<String> {
        Ok(self.db.one("SELECT value FROM settings WHERE key=?", p![k])?.map(|r| gs(&r, "value")).unwrap_or_default())
    }
    pub(crate) fn set_setting(&self, k: &str, v: &str) -> R<()> {
        self.db.exec("INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", p![k, v])?;
        Ok(())
    }
    pub(crate) fn now(&self) -> R<String> {
        Ok(self.db.one("SELECT datetime('now','localtime') v", p![])?.map(|r| gs(&r, "v")).unwrap_or_default())
    }

    /// المدخل الوحيد. كل عملية تُنفّذ كاملة أو لا تُنفّذ أبداً.
    pub fn call(&mut self, token: &str, action: &str, p: &Value) -> R<Value> {
        // عمليات لا يمكن أن تكون داخل معاملة
        match action {
            "login" => {
                let r = self.login(p)?;
                let warn = self.auto_backup().err().unwrap_or_default();
                let mut r = r;
                set(&mut r, "warn", warn);
                return Ok(r);
            }
            "backup_now" => {
                self.user(token)?.need_admin()?;
                return self.backup("manual").map(Value::from);
            }
            "backup_restore" => {
                self.user(token)?.need_admin()?;
                return self.restore(&text(p, "file"));
            }
            _ => {}
        }
        self.db.batch("BEGIN IMMEDIATE")?;
        let r = self.dispatch(token, action, p).and_then(|v| self.db.batch("COMMIT").map(|_| v));
        if r.is_err() {
            let _ = self.db.batch("ROLLBACK");
        }
        r
    }

    fn dispatch(&mut self, token: &str, action: &str, p: &Value) -> R<Value> {
        match action {
            "boot" => return self.boot(token),
            "setup" => return self.setup(p),
            "recover" => return self.recover(p),
            "logout" => {
                self.sessions.remove(token);
                return Ok(Value::Null);
            }
            _ => {}
        }
        let u = &self.user(token)?;
        match action {
            "password_change" => self.password_change(u, p),
            "settings_save" => self.settings_save(u, p),
            "users" => self.users(u),
            "user_save" => self.user_save(u, p),
            "backup_list" => self.backup_list(u),

            "find" => self.find(u, p),
            "shortcuts" => self.shortcuts(),
            "shortcuts_save" => self.shortcuts_save(p),
            "products" => self.products(u, p),
            "product_save" => self.product_save(u, p),
            "product_delete" => self.product_delete(u, p),

            "sale_save" => self.sale_save(u, p),
            "sales" => self.sales(u, p),
            "sale" => self.sale(u, p),
            "sale_return" => self.sale_return(u, p),
            "buy_save" => self.buy_save(u, p),
            "buys" => self.buys(u, p),
            "buy" => self.buy(u, p),
            "buy_cancel" => self.buy_cancel(u, p),

            "names" => self.names(p),
            "debtors" => self.debtors(u, p),
            "debt_change" => self.debt_change(u, p),
            "debtor" => self.debtor(u, p),
            "debtor_save" => self.debtor_save(u, p),
            "debtor_delete" => self.debtor_delete(u, p),
            "movement_delete" => self.movement_delete(u, p),
            _ => Err("عملية غير معروفة".into()),
        }
    }
}
