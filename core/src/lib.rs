//! نواة نظام البيع. لا تعتمد على الواجهة: كل عملية تمر من `App::call`.
#[macro_use]
pub mod db;
mod admin;
mod cash;
pub mod net;
mod sales;
mod stock;

use db::{Db, R};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// المفتاح، الاسم، الوصف، المجموعة
pub const PERMS: &[(&str, &str, &str, &str)] = &[
    ("sell", "نقطة البيع", "إنشاء طلبات البيع وإرسالها للكاشير", "المبيعات"),
    ("lines_pos", "نقطة بيع الخطوط", "بيع الخطوط واختيار السيريال وإرسال الطلب للكاشير", "المبيعات"),
    ("cashier", "الكاشير", "تأكيد الدفع وإلغاء الطلبات", "المبيعات"),
    ("cashier_log", "سجل الكاشير", "عرض الورديات المغلقة وتقارير التصفير", "المبيعات"),
    ("return", "المرتجعات", "تنفيذ عمليات الإرجاع", "المبيعات"),
    ("customers", "الزبائن", "عرض الزبائن وفواتيرهم", "المبيعات"),
    ("debts", "المديونون", "عرض الديون وتسجيل تسديدها", "المبيعات"),
    ("balances", "الأرصدة", "إدارة بطاقات الرصيد وتوزيعها على موظفي القسم", "المبيعات"),
    ("purchase", "الشراء", "تسجيل مشتريات جديدة ومستعملة وإضافتها للمخزن", "المشتريات"),
    ("lines_purchase", "شراء الخطوط", "تسجيل فواتير شراء الخطوط بمسح السيريالات", "المشتريات"),
    ("purchases_log", "فواتير الشراء", "عرض فواتير الشراء وطباعة وصولاتها", "المشتريات"),
    ("archive", "سجل المشتريات", "أرشفة مشتريات للحفظ فقط دون أي تأثير في المخزن أو الصندوق", "المشتريات"),
    ("inventory", "المخزن", "عرض المخزن وقيمته", "المخزن"),
    ("lines_stock", "مخزن الخطوط", "إضافة الخطوط بالسكنر وعرض السيريالات", "المخزن"),
    ("damaged", "التوالف", "تحويل المواد إلى التوالف وإرجاعها", "المخزن"),
    ("stocktake", "الجرد", "إجراء الجرد بالباركود", "المخزن"),
    ("admin", "إدارة المواد", "إضافة وتعديل وحذف المواد وطباعة الباركود", "الإدارة"),
    ("departments", "الأقسام", "إضافة الأقسام وتعديلها وحذفها", "الإدارة"),
    ("invoice_settings", "تخصيص الفاتورة", "تعديل شكل الفاتورة وبيانات المتجر", "الإدارة"),
    ("sales_log", "سجل بيع", "عرض مبيعات كل قسم اليومية", "الإدارة"),
];

/// عمليات لا تُنفذ إلا من الحاسبة الرئيسية نفسها
const LOCAL_ONLY: &[&str] = &["setup", "recover", "backup_now", "backup_list", "backup_restore", "reset", "network", "network_save"];

/// إصدار بنية قاعدة البيانات
pub(crate) const DB_VERSION: i64 = 3;

#[derive(Clone, Default)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub admin: bool,
    pub perms: Vec<String>,
    /// فارغة = كل الأقسام
    pub depts: Vec<i64>,
}

impl User {
    pub fn can(&self, perm: &str) -> bool {
        self.admin || self.perms.iter().any(|x| x == perm)
    }
    pub fn need(&self, perms: &[&str]) -> R<()> {
        if perms.iter().any(|p| self.can(p)) {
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
    pub fn sees(&self, dept: i64) -> bool {
        self.depts.is_empty() || self.depts.contains(&dept)
    }
    /// شرط SQL على أقسام الموظف؛ الأرقام صحيحة من قاعدة البيانات فلا خطر حقن
    pub fn dept_sql(&self, col: &str) -> String {
        if self.depts.is_empty() {
            String::new()
        } else {
            let ids: Vec<String> = self.depts.iter().map(|d| d.to_string()).collect();
            format!(" AND {col} IN ({})", ids.join(","))
        }
    }
}

pub struct App {
    pub db: Db,
    path: PathBuf,
    backups: PathBuf,
    sessions: HashMap<String, i64>,
    fails: HashMap<String, (u32, Option<Instant>)>,
    boot_id: String,
}

// ---- قراءة المدخلات ----
pub(crate) const MAX_MONEY: i64 = 1_000_000_000_000;
pub(crate) const MAX_QTY: i64 = 1_000_000;
pub(crate) const NOW: &str = "datetime('now','localtime')";
pub(crate) const TODAY: &str = "date('now','localtime')";

/// الأرقام العربية إلى لاتينية وحذف محارف التحكم التي ترسلها بعض أجهزة السكنر
pub(crate) fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '\u{0660}'..='\u{0669}' => char::from(b'0' + (c as u32 - 0x0660) as u8),
            '\u{06F0}'..='\u{06F9}' => char::from(b'0' + (c as u32 - 0x06F0) as u8),
            _ => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}
pub(crate) fn text(p: &Value, k: &str) -> String {
    let s = p.get(k).and_then(|v| v.as_str()).unwrap_or("").trim();
    s.chars().take(500).collect()
}
pub(crate) fn need_text(p: &Value, k: &str, label: &str) -> R<String> {
    let s: String = text(p, k).chars().take(120).collect();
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
pub(crate) fn money(p: &Value, k: &str, label: &str) -> R<i64> {
    ranged(p, k, 0, MAX_MONEY, label)
}
pub(crate) fn opt_money(p: &Value, k: &str, label: &str) -> R<Value> {
    if has(p, k) {
        Ok(Value::from(money(p, k, label)?))
    } else {
        Ok(Value::Null)
    }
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
pub(crate) fn cur(p: &Value) -> &'static str {
    if text(p, "cur") == "usd" {
        "usd"
    } else {
        "main"
    }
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
/// نص بحث آمن لـ LIKE
pub(crate) fn like(p: &Value, k: &str) -> (String, String) {
    let q = clean(&text(p, k)).replace(['%', '_'], "");
    (q.clone(), format!("%{q}%"))
}
/// المجموع مفصولاً حسب العملة
#[derive(Default, Clone, Copy)]
pub(crate) struct Two {
    pub main: i64,
    pub usd: i64,
}
impl Two {
    pub fn add(&mut self, cur: &str, v: i64) {
        if cur == "usd" {
            self.usd += v
        } else {
            self.main += v
        }
    }
    pub fn json(&self) -> Value {
        obj! {"main" => self.main, "usd" => self.usd}
    }
}

impl App {
    pub fn open(path: &Path, backups: &Path) -> R<App> {
        let app = App {
            db: Db::open(path)?,
            path: path.to_path_buf(),
            backups: backups.to_path_buf(),
            sessions: HashMap::new(),
            fails: HashMap::new(),
            boot_id: admin::random_hex(4)?,
        };
        app.init()?;
        Ok(app)
    }

    pub(crate) fn init(&self) -> R<()> {
        self.db.batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
        let ver = self.db.int("PRAGMA user_version", p![])?;
        if ver > DB_VERSION {
            return Err("قاعدة البيانات من إصدار أحدث من هذا البرنامج. حدّث البرنامج أولاً.".into());
        }
        // الترقية من 2 إلى 3: نسخة احتياطية أولاً، ثم تُنفذ كلها أو لا يُنفذ منها شيء
        let upgrade = if ver == 2 {
            self.backup("before-update")?;
            "ALTER TABLE serials ADD COLUMN purchase_id INTEGER;
             ALTER TABLE purchase_items ADD COLUMN serials TEXT NOT NULL DEFAULT '';
             ALTER TABLE sheets ADD COLUMN is_lines INTEGER NOT NULL DEFAULT 0;
             UPDATE users SET perms=perms||',lines_purchase' WHERE ','||perms||',' LIKE '%,lines_stock,%';
             UPDATE users SET perms=perms||',archive' WHERE ','||perms||',' LIKE '%,purchase,%';"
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
        self.load_user(id)
    }
    pub(crate) fn load_user(&self, id: i64) -> R<User> {
        let u = self.db.one("SELECT * FROM users WHERE id=? AND active=1 AND deleted=0", p![id])?.ok_or("سجّل الدخول أولاً")?;
        let depts = self.db.rows("SELECT department_id d FROM user_departments WHERE user_id=?", p![id])?;
        let admin = gi(&u, "admin") == 1;
        Ok(User {
            id,
            name: gs(&u, "name"),
            admin,
            perms: gs(&u, "perms").split(',').filter(|s| !s.is_empty()).map(String::from).collect(),
            depts: if admin { vec![] } else { depts.iter().map(|d| gi(d, "d")).collect() },
        })
    }

    pub(crate) fn setting(&self, k: &str) -> R<String> {
        Ok(self.db.one("SELECT value FROM settings WHERE key=?", p![k])?.map(|r| gs(&r, "value")).unwrap_or_default())
    }
    pub(crate) fn set_setting(&self, k: &str, v: &str) -> R<()> {
        self.db.exec("INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", p![k, v])?;
        Ok(())
    }
    pub(crate) fn scalar(&self, expr: &str) -> R<String> {
        Ok(self.db.one(&format!("SELECT {expr} v"), p![])?.map(|r| gs(&r, "v")).unwrap_or_default())
    }

    /// المدخل الوحيد. كل عملية تُنفّذ كاملة أو لا تُنفّذ أبداً. remote = الطلب قادم من جهاز على الشبكة.
    pub fn call(&mut self, token: &str, action: &str, p: &Value, remote: bool) -> R<Value> {
        if remote && LOCAL_ONLY.contains(&action) {
            return Err("هذه العملية من الحاسبة الرئيسية فقط".into());
        }
        if !self.db.conn.is_autocommit() {
            self.db.batch("ROLLBACK")?;
        }
        // عمليات لا يمكن أن تكون داخل معاملة
        match action {
            "backup_now" => {
                self.user(token)?.need_admin()?;
                return self.backup("manual").map(Value::from);
            }
            "backup_restore" => {
                self.user(token)?.need_admin()?;
                return self.restore(&text(p, "file"));
            }
            "reset" => {
                self.user(token)?.need_admin()?;
                return self.reset(p);
            }
            "login" => {
                let r = self.login(p)?;
                let _ = self.auto_backup();
                return Ok(r);
            }
            _ => {}
        }
        self.db.batch("BEGIN IMMEDIATE")?;
        match self.dispatch(token, action, p) {
            Ok(v) => {
                if let Err(e) = self.db.batch("COMMIT") {
                    let _ = self.db.batch("ROLLBACK");
                    return Err(e);
                }
                Ok(v)
            }
            Err(e) => {
                let _ = self.db.batch("ROLLBACK");
                Err(e)
            }
        }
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
        let u = self.user(token)?;
        let u = &u;
        match action {
            "pulse" => self.pulse(u),
            "bell" => self.bell(u),
            "bell_read" => self.bell_read(u),
            "password_change" => self.password_change(u, p),
            "settings_save" => self.settings_save(u, p),
            "network" => self.network(u),
            "network_save" => self.network_save(u, p),
            "backup_list" => self.backup_list(u),
            "accounts" => self.accounts(u),
            "account_save" => self.account_save(u, p),
            "account_state" => self.account_state(u, p),
            "departments" => self.departments(u, p),
            "department_save" => self.department_save(u, p),

            "materials" => self.materials(u, p),
            "product" => self.product_get(u, p),
            "product_save" => self.product_save(u, p),
            "product_delete" => self.product_delete(u, p),
            "images" => self.images(p),
            "inventory" => self.inventory(u, p),
            "lines" => self.lines(u),
            "serials" => self.serials(u, p),
            "serials_add" => self.serials_add(u, p),
            "serial_delete" => self.serial_delete(u, p),
            "damaged" => self.damaged(u),
            "damaged_move" => self.damaged_move(u, p),
            "stocktake" => self.stocktake(u, p),
            "stocktake_save" => self.stocktake_save(u, p),
            "stocktake_lines" => self.stocktake_lines(u, p),
            "serials_lookup" => self.serials_lookup(u, p),
            "stocktake_lines_save" => self.stocktake_lines_save(u, p),
            "sheets" => self.sheets(u),
            "sheet" => self.sheet(u, p),
            "sheet_apply" => self.sheet_apply(u, p),
            "balances" => self.balances(u),
            "balance_ledger" => self.balance_ledger(u, p),
            "balance_action" => self.balance_action(u, p),

            "pos" => self.pos(u, p),
            "checkout" => self.checkout(u, p),
            "sell_balance" => self.sell_balance(u, p),
            "invoice" => self.invoice(u, p),
            "pending" => self.pending(u),
            "confirm" => self.confirm(u, p),
            "cancel" => self.cancel(u, p),
            "item_remove" => self.item_remove(u, p),
            "cashier_note" => self.cashier_note(u, p),
            "returnable" => self.returnable(u, p),
            "return_save" => self.return_save(u, p),
            "invoice_return" => self.invoice_return(u, p),
            "returns" => self.returns(u, p),

            "shift_open" => self.shift_open(u),
            "shift_close" => self.shift_close(u, p),
            "shifts" => self.shifts(u, p),
            "shift" => self.shift(u, p),
            "customers" => self.customers(u, p),
            "customer_invoices" => self.customer_invoices(u, p),
            "debts" => self.debts(u, p),
            "debt_person" => self.debt_person(u, p),
            "debt_pay" => self.debt_pay(u, p),
            "purchase_data" => self.purchase_data(u),
            "purchase_save" => self.purchase_save(u, p),
            "lines_purchase_data" => self.lines_purchase_data(u),
            "lines_purchase_check" => self.lines_purchase_check(u, p),
            "lines_purchase_save" => self.lines_purchase_save(u, p),
            "archives" => self.archives(u, p),
            "archive" => self.archive(u, p),
            "archive_save" => self.archive_save(u, p),
            "archive_cancel" => self.archive_cancel(u, p),
            "purchase" => self.purchase(u, p),
            "purchases" => self.purchases(u, p),
            "purchase_cancel" => self.purchase_cancel(u, p),
            "sales_log" => self.sales_log(u, p),
            _ => Err("عملية غير معروفة".into()),
        }
    }

    pub(crate) fn lock_check(&self, who: &str) -> R<()> {
        if let Some((_, Some(t))) = self.fails.get(who) {
            if *t > Instant::now() {
                return Err("محاولات كثيرة خاطئة. انتظر نصف دقيقة ثم حاول مجدداً.".into());
            }
        }
        Ok(())
    }
    pub(crate) fn failed(&mut self, who: &str) {
        if self.fails.len() > 1000 {
            self.fails.clear();
        }
        let e = self.fails.entry(who.to_string()).or_insert((0, None));
        e.0 += 1;
        if e.0 >= 5 {
            *e = (0, Some(Instant::now() + Duration::from_secs(30)));
        }
    }
}
