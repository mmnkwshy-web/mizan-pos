//! اختبارات تمر بنفس الطريق الذي تستعمله الواجهة: `App::call`.
use pos_core::{obj, p, App};
use serde_json::Value;
use std::path::PathBuf;

struct T {
    app: App,
    tok: String,
    dir: PathBuf,
}
fn i(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(|x| x.as_i64()).unwrap_or_else(|| panic!("{k} مفقود في {v}"))
}
fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or_else(|| panic!("{k} مفقود في {v}")).to_string()
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a Vec<Value> {
    v.get(k).and_then(|x| x.as_array()).unwrap_or_else(|| panic!("{k} مفقود في {v}"))
}
impl T {
    fn new(name: &str) -> T {
        let dir = std::env::temp_dir().join(format!("kasher-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::open(&dir.join("k.db"), &dir.join("backups")).unwrap();
        let r = app.call("", "setup", &obj! {"store" => "محل", "name" => "علي", "password" => "1234"}).unwrap();
        T { app, tok: s(&r, "token"), dir }
    }
    fn ok(&mut self, a: &str, v: Value) -> Value {
        self.app.call(&self.tok.clone(), a, &v).unwrap_or_else(|e| panic!("{a}: {e}"))
    }
    fn err(&mut self, a: &str, v: Value) -> String {
        match self.app.call(&self.tok.clone(), a, &v) {
            Ok(v) => panic!("{a} كان يجب أن يفشل: {v}"),
            Err(e) => e,
        }
    }
    fn product(&mut self, name: &str, code: &str, price: i64, cost: i64, qty: i64) -> i64 {
        i(&self.ok("product_save", obj! {"name" => name, "barcode" => code, "price" => price, "cost" => cost, "qty" => qty}), "id")
    }
    fn qty(&mut self, id: i64) -> i64 {
        self.app.db.int("SELECT qty FROM products WHERE id=?", p![id]).unwrap()
    }
    fn balance(&mut self, name: &str) -> i64 {
        self.app.db.int("SELECT balance FROM customers WHERE name=?", p![name]).unwrap()
    }
}
impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
fn line(id: i64, qty: i64, price: i64) -> Value {
    obj! {"product_id" => id, "qty" => qty, "price" => price}
}

#[test]
fn cash_sale_and_return() {
    let mut t = T::new("cash");
    let a = t.product("شاحن", "111", 5000, 3000, 10);
    let v = t.ok("sale_save", obj! {"items" => vec![line(a, 3, 4500)]});
    assert_eq!((i(&v, "total"), i(&v, "paid"), i(&v, "debt"), i(&v, "pieces")), (13500, 13500, 0, 3));
    assert_eq!(t.qty(a), 7);
    // أكثر من المتوفر: لا يُحفظ شيء
    assert!(t.err("sale_save", obj! {"items" => vec![line(a, 1, 1), line(a, 7, 1)]}).contains("المتوفر"));
    assert_eq!(t.qty(a), 7);
    assert_eq!(t.app.db.int("SELECT COUNT(*) FROM sales", p![]).unwrap(), 1);
    let item = i(&arr(&v, "items")[0], "id");
    let r = t.ok("sale_return", obj! {"id" => i(&v, "id"), "items" => vec![obj!{"id" => item, "qty" => 1}]});
    assert_eq!((i(&r, "back_cash"), i(&r, "returned")), (4500, 4500));
    assert_eq!(t.qty(a), 8);
    t.err("sale_return", obj! {"id" => i(&v, "id"), "items" => vec![obj!{"id" => item, "qty" => 3}]});
    t.err("sale_return", obj! {"id" => i(&v, "id"), "items" => vec![obj!{"id" => item, "qty" => 0}]});
    let l = t.ok("sales", obj! {});
    assert_eq!((i(&l, "count"), i(&l, "cash"), i(&l, "profit")), (1, 9000, 3000));
    // السماح بالبيع بلا رصيد
    t.ok("settings_save", obj! {"store_name" => "محل", "oversell" => "1"});
    t.ok("sale_save", obj! {"items" => vec![line(a, 9, 0)]});
    assert_eq!(t.qty(a), -1);
}

#[test]
fn debts() {
    let mut t = T::new("debts");
    let a = t.product("سماعة", "", 10000, 6000, 10);
    let sale = |paid: i64, name: &str, phone: &str| obj! {"items" => vec![line(a, 2, 10000)], "debt" => true, "paid" => paid, "name" => name, "phone" => phone};
    assert!(t.err("sale_save", sale(0, "", "")).contains("اسم الزبون"));
    let v = t.ok("sale_save", sale(5000, "أحمد", "0770"));
    assert_eq!((i(&v, "debt"), i(&v, "balance")), (15000, 15000));
    // نفس الشخص بكتابة مختلفة للاسم وبأرقام عربية
    t.ok("sale_save", sale(0, "احمد", "٠٧٧٠"));
    assert_eq!(t.balance("أحمد"), 35000);
    // شخص آخر بنفس الاسم وهاتف مختلف، وبعدها الاسم وحده لا يكفي
    t.ok("sale_save", sale(0, "أحمد", "0780"));
    assert!(t.err("sale_save", sale(0, "أحمد", "")).contains("رقم الهاتف"));
    let d = t.ok("debtors", obj! {"q" => "احمد"});
    assert_eq!((i(&d, "count"), i(&d, "total")), (2, 55000));
    let id = i(&arr(&d, "rows")[0], "id");
    t.err("debt_change", obj! {"pay" => true, "id" => id, "amount" => 35001});
    let r = t.ok("debt_change", obj! {"pay" => true, "id" => id, "amount" => 30000});
    assert_eq!((i(&r, "amount"), i(&r, "balance")), (-30000, 5000));
    // إرجاع بقيمة 20000 والدين المتبقي 5000: يُصفّر الدين ويُرد 15000 نقداً
    let item = i(&arr(&v, "items")[0], "id");
    let r = t.ok("sale_return", obj! {"id" => i(&v, "id"), "items" => vec![obj!{"id" => item, "qty" => 2}]});
    assert_eq!((i(&r, "back_debt"), i(&r, "back_cash")), (5000, 15000));
    t.ok("debt_change", obj! {"name" => "سعد", "amount" => 7000, "note" => "دين قديم"});
    let l = t.ok("debtor", obj! {"id" => id});
    assert_eq!((arr(&l, "rows").len(), i(&l, "balance")), (4, 0));
    // الرصيد يساوي مجموع الحركات دائماً
    assert_eq!(t.app.db.int("SELECT COUNT(*) FROM customers c WHERE balance<>(SELECT COALESCE(SUM(amount),0) FROM ledger WHERE customer_id=c.id)", p![]).unwrap(), 0);
    // المقبوض: 5000 عند البيع + 30000 تسديد − 15000 مرجع
    assert_eq!(i(&t.ok("sales", obj! {}), "cash"), 20000);
}

#[test]
fn discount() {
    let mut t = T::new("discount");
    let a = t.product("شاحن", "1", 1000, 600, 100);
    t.err("sale_save", obj! {"items" => vec![line(a, 1, 1000)], "discount" => 1001});
    let v = t.ok("sale_save", obj! {"items" => vec![line(a, 3, 1000)], "discount" => 500});
    assert_eq!((i(&v, "total"), i(&v, "paid"), i(&v, "discount")), (2500, 2500, 500));
    assert_eq!(i(&t.ok("sales", obj! {}), "profit"), 700);
    // إرجاع قطعة قطعة: المجموع المُرجع يساوي المدفوع بالضبط
    let item = i(&arr(&v, "items")[0], "id");
    let one = obj! {"id" => i(&v, "id"), "items" => vec![obj!{"id" => item, "qty" => 1}]};
    let got: Vec<i64> = (0..3).map(|_| i(&t.ok("sale_return", one.clone()), "back_cash")).collect();
    assert_eq!(got, [833, 833, 834]);
    let l = t.ok("sales", obj! {});
    assert_eq!((i(&l, "cash"), i(&l, "profit")), (0, 0));
    // مع الدين: المتبقي يُحسب بعد الخصم
    let v = t.ok("sale_save", obj! {"items" => vec![line(a, 2, 1000)], "discount" => 200, "debt" => true, "paid" => 800, "name" => "سعد"});
    assert_eq!(i(&v, "debt"), 1000);
}

#[test]
fn debtor_account() {
    let mut t = T::new("account");
    t.ok("debt_change", obj! {"name" => "سعد", "amount" => 50000});
    let id = i(&arr(&t.ok("debtors", obj! {}), "rows")[0], "id");
    t.ok("debt_change", obj! {"pay" => true, "id" => id, "amount" => 20000});
    assert_eq!(t.balance("سعد"), 30000);
    let c = t.ok("debtor", obj! {"id" => id});
    let (pay, add) = (i(&arr(&c, "rows")[0], "id"), i(&arr(&c, "rows")[1], "id"));
    t.err("movement_delete", obj! {"id" => add}).contains("لا يمكن");
    t.ok("movement_delete", obj! {"id" => pay});
    assert_eq!(t.balance("سعد"), 50000);
    assert_eq!(i(&t.ok("sales", obj! {}), "cash"), 0);
    t.ok("debtor_save", obj! {"id" => id, "name" => "سعد محمود", "phone" => "0770", "balance" => 45000});
    assert_eq!(t.balance("سعد محمود"), 45000);
    t.ok("debt_change", obj! {"name" => "علي", "phone" => "0780", "amount" => 5});
    assert!(t.err("debtor_save", obj! {"id" => id, "name" => "علي", "phone" => "0780", "balance" => 1}).contains("آخر"));
    t.ok("debtor_delete", obj! {"id" => id});
    assert_eq!(i(&t.ok("debtors", obj! {}), "count"), 1);
    assert_eq!(t.app.db.int("SELECT COUNT(*) FROM customers c WHERE balance<>(SELECT COALESCE(SUM(amount),0) FROM ledger WHERE customer_id=c.id)", p![]).unwrap(), 0);
}

#[test]
fn shortcuts() {
    let mut t = T::new("shortcuts");
    let (a, b) = (t.product("ماء", "1", 250, 100, 10), t.product("كيس", "2", 100, 50, 10));
    let set = |x: Vec<(i64, &str)>| obj! {"items" => x.into_iter().map(|(id, l)| obj! {"id" => id, "label" => l}).collect::<Vec<_>>()};
    t.ok("shortcuts_save", set(vec![(b, "كيس صغير"), (a, ""), (b, "مكرر"), (999, "غير موجود")]));
    let r = t.ok("shortcuts", obj! {});
    let ids: Vec<i64> = r.as_array().unwrap().iter().map(|x| i(x, "id")).collect();
    assert_eq!(ids, [b, a]);
    assert_eq!(s(&r.as_array().unwrap()[0], "label"), "كيس صغير");
    t.ok("product_delete", obj! {"id" => b});
    assert_eq!(t.ok("shortcuts", obj! {}).as_array().unwrap().len(), 1);
}

/// قاعدة بيانات الإصدار 1.0.0 تُرقّى وتبقى فواتيرها
#[test]
fn upgrade_from_first_version() {
    let mut t = T::new("upgrade");
    let a = t.product("مادة", "1", 1000, 1, 5);
    t.ok("sale_save", obj! {"items" => vec![line(a, 2, 1000)]});
    t.app.db.batch("ALTER TABLE sales DROP COLUMN discount; PRAGMA user_version=1;").unwrap();
    t.app = App::open(&t.dir.join("k.db"), &t.dir.join("backups")).unwrap();
    t.tok = s(&t.app.call("", "login", &obj! {"name" => "علي", "password" => "1234"}).unwrap(), "token");
    let l = t.ok("sales", obj! {});
    assert_eq!((i(&l, "total"), i(&l, "discount")), (2000, 0));
    t.ok("sale_save", obj! {"items" => vec![line(a, 1, 1000)], "discount" => 100});
    assert!(std::fs::read_dir(t.dir.join("backups")).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().contains("before-update")));
}

#[test]
fn buying() {
    let mut t = T::new("buy");
    let a = t.product("كيبل", "555", 3000, 1000, 1);
    let item = |id: i64, name: &str, code: &str, q: i64, cost: i64, price: i64| obj! {"product_id" => id, "name" => name, "barcode" => code, "qty" => q, "cost" => cost, "price" => price};
    let b = t.ok("buy_save", obj! {"supplier" => "مجهز", "items" => vec![item(a, "", "", 5, 1200, 3500), item(0, "كفر", "", 10, 500, 2000)]});
    assert_eq!((i(&b, "total"), i(&b, "pieces")), (11000, 15));
    assert_eq!(t.qty(a), 6);
    let new = &arr(&b, "items")[1];
    assert_eq!(s(new, "barcode").len(), 8);
    let f = t.ok("find", obj! {"q" => s(new, "barcode")});
    assert_eq!(i(f.get("exact").unwrap(), "price"), 2000);
    assert!(t.err("buy_save", obj! {"items" => vec![item(0, "آخر", "555", 1, 1, 1)]}).contains("مسجل"));
    t.ok("buy_cancel", obj! {"id" => i(&b, "id")});
    assert_eq!(t.qty(a), 1);
    t.err("buy_cancel", obj! {"id" => i(&b, "id")});
    // بيع جزء من البضاعة يمنع الإلغاء، ولا يتغير شيء
    let b = t.ok("buy_save", obj! {"items" => vec![item(a, "", "", 5, 1200, 3500)]});
    t.ok("sale_save", obj! {"items" => vec![line(a, 3, 3500)]});
    t.err("buy_cancel", obj! {"id" => i(&b, "id")});
    assert_eq!(t.qty(a), 3);
    assert_eq!(i(&t.ok("buys", obj! {}), "count"), 2);
}

#[test]
fn products_and_search() {
    let mut t = T::new("products");
    let a = t.product("شاحن أصلي سريع", "6291041500213", 1, 1, 5);
    t.product("شاحن تقليد", "", 1, 1, 0);
    assert_eq!(arr(&t.ok("find", obj! {"q" => "سريع اصلي"}), "list").len(), 1);
    assert_eq!(arr(&t.ok("find", obj! {"q" => "شاحن"}), "list").len(), 2);
    assert_eq!(i(t.ok("find", obj! {"q" => "٦٢٩١٠٤١٥٠٠٢١٣\r"}).get("exact").unwrap(), "id"), a);
    assert_eq!(i(&t.ok("products", obj! {"low" => true}), "count"), 1);
    assert!(t.err("product_save", obj! {"name" => "س", "barcode" => "6291041500213"}).contains("مسجل"));
    t.ok("sale_save", obj! {"items" => vec![line(a, 1, 1)]});
    t.ok("product_delete", obj! {"id" => a});
    t.err("sale_save", obj! {"items" => vec![line(a, 1, 1)]});
    t.product("بديل", "6291041500213", 1, 1, 1);
}

#[test]
fn users_and_permissions() {
    let mut t = T::new("users");
    t.ok("user_save", obj! {"name" => "حسن", "password" => "9999", "perms" => vec!["stock"], "active" => true});
    let me = t.app.db.int("SELECT id FROM users WHERE name='علي'", p![]).unwrap();
    assert!(t.err("user_save", obj! {"id" => me, "name" => "علي", "admin" => false, "active" => true}).contains("مدير"));
    let admin = t.tok.clone();
    t.tok = s(&t.app.call("", "login", &obj! {"name" => "حسن", "password" => "٩٩٩٩"}).unwrap(), "token");
    t.ok("products", obj! {});
    for a in ["sales", "sale", "buys", "debtors", "debtor", "debtor_save", "debtor_delete", "movement_delete", "users", "backup_now", "backup_list", "settings_save", "sale_return", "buy_save", "debt_change", "user_save", "backup_restore"] {
        assert!(t.err(a, obj! {}).contains("صلاحية") || t.err(a, obj! {}).contains("للمدير"), "{a}");
    }
    assert!(t.app.call(&admin, "users", &obj! {}).is_err());
    assert!(t.app.call("", "products", &obj! {}).is_err());
    for _ in 0..5 {
        t.app.call("", "login", &obj! {"name" => "علي", "password" => "xxxx"}).unwrap_err();
    }
    assert!(t.app.call("", "login", &obj! {"name" => "علي", "password" => "1234"}).unwrap_err().contains("انتظر"));
}

#[test]
fn recovery_and_backup() {
    let mut t = T::new("backup");
    let a = t.product("مادة", "1", 1, 1, 5);
    let f = t.ok("backup_now", obj! {});
    t.ok("sale_save", obj! {"items" => vec![line(a, 2, 1)]});
    t.ok("backup_restore", obj! {"file" => f});
    assert_eq!(t.qty(a), 5);
    let r = t.app.call("", "login", &obj! {"name" => "علي", "password" => "1234"}).unwrap();
    assert_eq!(s(&r, "warn"), "");
    t.tok = s(&r, "token");
    t.err("backup_restore", obj! {"file" => "../k.db"});
    assert!(t.app.call("", "recover", &obj! {"code" => "AAAA-BBBB-CCCC", "password" => "5555"}).is_err());
}

/// 300 ألف مادة: البحث والبيع يبقيان سريعين
#[test]
fn many_products() {
    let mut t = T::new("many");
    t.app.db.batch("BEGIN; WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<300000)
        INSERT INTO products(name,barcode,norm,price,cost,qty) SELECT 'مادة رقم '||i, 'P'||i, 'ماده رقم '||i||' p'||i, 1000, 500, 100 FROM n; COMMIT;").unwrap();
    let mut timed = |a: &str, v: Value| {
        let at = std::time::Instant::now();
        let r = t.ok(a, v.clone());
        let ms = at.elapsed().as_millis();
        println!("{a} {v}: {ms}ms");
        assert!(ms < 2000, "{a} بطيء: {ms}ms");
        r
    };
    let f = timed("find", obj! {"q" => "P299999"});
    let id = i(f.get("exact").unwrap(), "id");
    assert_eq!(arr(&timed("find", obj! {"q" => "رقم 29999"}), "list").len(), 12);
    timed("find", obj! {"q" => "لا يوجد"});
    timed("products", obj! {});
    timed("products", obj! {"q" => "9999", "page" => 1});
    timed("products", obj! {"page" => 5999});
    timed("products", obj! {"low" => true});
    timed("sale_save", obj! {"items" => vec![line(id, 1, 1000)]});
}
