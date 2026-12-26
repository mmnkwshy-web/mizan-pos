//! نواة نظام البيع. لا تعتمد على الواجهة: كل عملية تمر من `App::call`.
#[macro_use]
pub mod db;
mod admin;
mod reports;
mod sales;
mod stock;

use db::{Db, R};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const PERMS: &[(&str, &str)] = &[
    ("pos", "نقطة البيع"),
    ("cashier", "الكاشير واستلام المبالغ"),
    ("discount", "الخصم وتغيير السعر"),
    ("returns", "المرتجعات"),
    ("customers", "الزبائن"),
    ("products", "المخزن وإضافة المواد"),
    ("cost", "رؤية سعر الكلفة والأرباح"),
    ("purchase", "الشراء"),
    ("stocktake", "الجرد"),
    ("wallets", "توزيع أرصدة الموظفين"),
    ("reports", "التقارير"),
    ("users", "الموظفون والأقسام"),
    ("settings", "الإعدادات والنسخ الاحتياطي"),
];

#[derive(Clone, Default)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub admin: bool,
    pub perms: Vec<String>,
    pub department_id: i64,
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
}

pub struct App {
    pub db: Db,
    path: PathBuf,
    backups: PathBuf,
    user_id: Option<i64>,
    fails: u32,
    locked_until: Option<Instant>,
}

// ---- قراءة المدخلات ----
pub(crate) const MAX_MONEY: i64 = 1_000_000_000_000_000;
pub(crate) const MAX_QTY: i64 = 1_000_000;

pub(crate) fn text(p: &Value, k: &str) -> String {
    p.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string()
}
pub(crate) fn need_text(p: &Value, k: &str, label: &str) -> R<String> {
    let s = text(p, k);
    if s.is_empty() {
        return Err(format!("أدخل {label}"));
    }
    if s.chars().count() > 300 {
        return Err(format!("{label} طويل جداً"));
    }
    Ok(s)
}
/// رقم صحيح؛ الغائب صفر، وغير الصحيح خطأ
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
pub(crate) fn money(p: &Value, k: &str, label: &str) -> R<i64> {
    ranged(p, k, 0, MAX_MONEY, label)
}
pub(crate) fn has(p: &Value, k: &str) -> bool {
    p.get(k).map(|v| !v.is_null()).unwrap_or(false)
}
pub(crate) fn flag(p: &Value, k: &str) -> bool {
    p.get(k).and_then(|v| v.as_bool()).unwrap_or(false)
}
pub(crate) fn list<'a>(p: &'a Value, k: &str) -> &'a [Value] {
    p.get(k).and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[])
}
pub(crate) fn opt_id(id: i64) -> Value {
    if id > 0 {
        Value::from(id)
    } else {
        Value::Null
    }
}
pub(crate) fn gi(row: &Value, k: &str) -> i64 {
    row.get(k).and_then(|v| v.as_i64()).unwrap_or(0)
}
pub(crate) fn gs(row: &Value, k: &str) -> String {
    row.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

pub(crate) const NOW: &str = "datetime('now','localtime')";

impl App {
    pub fn open(path: &Path, backups: &Path) -> R<App> {
        let db = Db::open(path)?;
        let app = App {
            db,
            path: path.to_path_buf(),
            backups: backups.to_path_buf(),
            user_id: None,
            fails: 0,
            locked_until: None,
        };
        app.init()?;
        Ok(app)
    }

    pub(crate) fn init(&self) -> R<()> {
        self.db.batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
        )?;
        let v = self.db.int("PRAGMA user_version", p![])?;
        if v > 1 {
            return Err("قاعدة البيانات من إصدار أحدث من هذا البرنامج. حدّث البرنامج أولاً.".into());
        }
        self.db.batch(include_str!("schema.sql"))?;
        self.db.batch("PRAGMA user_version=1;")
    }

    pub(crate) fn user(&self) -> R<User> {
        let id = self.user_id.ok_or("سجّل الدخول أولاً")?;
        let u = self
            .db
            .one("SELECT * FROM users WHERE id=? AND active=1", p![id])?
            .ok_or("هذا الحساب موقوف")?;
        Ok(User {
            id,
            name: gs(&u, "name"),
            admin: gi(&u, "admin") == 1,
            perms: gs(&u, "perms").split(',').filter(|s| !s.is_empty()).map(String::from).collect(),
            department_id: gi(&u, "department_id"),
        })
    }

    pub(crate) fn setting(&self, k: &str) -> R<String> {
        Ok(self
            .db
            .one("SELECT value FROM settings WHERE key=?", p![k])?
            .map(|r| gs(&r, "value"))
            .unwrap_or_default())
    }
    pub(crate) fn set_setting(&self, k: &str, v: &str) -> R<()> {
        self.db.exec("INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", p![k, v])?;
        Ok(())
    }

    /// المدخل الوحيد من الواجهة. كل عملية تُنفّذ كاملة أو لا تُنفّذ أبداً.
    pub fn call(&mut self, action: &str, p: &Value) -> R<Value> {
        if !self.db.conn.is_autocommit() {
            self.db.batch("ROLLBACK")?;
        }
        // عمليات لا يمكن أن تكون داخل معاملة
        match action {
            "backup_now" => {
                self.user()?.need("settings")?;
                return self.backup("manual").map(Value::from);
            }
            "backup_restore" => {
                let u = self.user()?;
                if !u.admin {
                    return Err("استعادة النسخة للمدير فقط".into());
                }
                return self.restore(&text(p, "file"));
            }
            "login" => {
                let r = self.login(p)?;
                let _ = self.auto_backup();
                return Ok(r);
            }
            _ => {}
        }
        self.db.batch("BEGIN IMMEDIATE")?;
        match self.dispatch(action, p) {
            Ok(v) => {
                self.db.batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = self.db.batch("ROLLBACK");
                Err(e)
            }
        }
    }

    fn dispatch(&mut self, action: &str, p: &Value) -> R<Value> {
        // قبل تسجيل الدخول
        match action {
            "boot" => return self.boot(),
            "setup" => return self.setup(p),
            "recover" => return self.recover(p),
            "logout" => {
                self.user_id = None;
                return Ok(Value::Null);
            }
            _ => {}
        }
        let u = self.user()?;
        match action {
            "me" => self.me(),
            "password_change" => self.password_change(&u, p),
            "settings_save" => self.settings_save(&u, p),
            "backup_list" => self.backup_list(&u),
            "users_list" => self.users_list(&u),
            "user_save" => self.user_save(&u, p),
            "departments" => self.departments(),
            "department_save" => self.department_save(&u, p),

            "products" => self.products(&u, p),
            "product_save" => self.product_save(&u, p),
            "product_archive" => self.product_archive(&u, p),
            "stock_adjust" => self.stock_adjust(&u, p),
            "stock_moves" => self.stock_moves(&u, p),
            "serials" => self.serials(&u, p),
            "serials_add" => self.serials_add(&u, p),
            "serial_edit" => self.serial_edit(&u, p),
            "lookup" => self.lookup(&u, p),
            "purchase_save" => self.purchase_save(&u, p),
            "purchases" => self.purchases(&u, p),
            "stocktake_open" => self.stocktake_open(&u, p),
            "stocktake_get" => self.stocktake_get(&u, p),
            "stocktake_scan" => self.stocktake_scan(&u, p),
            "stocktake_set" => self.stocktake_set(&u, p),
            "stocktake_close" => self.stocktake_close(&u, p),
            "stocktakes" => self.stocktakes(&u),
            "wallets" => self.wallets(&u),
            "wallet_allocate" => self.wallet_allocate(&u, p),
            "wallet_moves" => self.wallet_moves(&u, p),

            "customers" => self.customers(&u, p),
            "customer_save" => self.customer_save(&u, p),
            "sale_create" => self.sale_create(&u, p),
            "sale_pay" => self.sale_pay(&u, p),
            "sale_cancel" => self.sale_cancel(&u, p),
            "invoice" => self.invoice(&u, p),
            "invoices" => self.invoices(&u, p),
            "return_save" => self.return_save(&u, p),
            "returns" => self.returns(&u, p),
            "notices" => self.notices(&u),
            "notices_seen" => self.notices_seen(&u),
            "report" => self.report(&u, p),
            _ => Err("عملية غير معروفة".into()),
        }
    }

    pub(crate) fn lock_check(&self) -> R<()> {
        if let Some(t) = self.locked_until {
            if t > Instant::now() {
                return Err("محاولات كثيرة خاطئة. انتظر نصف دقيقة ثم حاول مجدداً.".into());
            }
        }
        Ok(())
    }
    pub(crate) fn failed(&mut self) {
        self.fails += 1;
        if self.fails >= 5 {
            self.fails = 0;
            self.locked_until = Some(Instant::now() + Duration::from_secs(30));
        }
    }
    pub(crate) fn logged_in(&mut self, id: i64) {
        self.fails = 0;
        self.user_id = Some(id);
    }
}
