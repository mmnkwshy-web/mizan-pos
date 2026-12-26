use pos_core::{obj, App};
use serde_json::Value;

struct T(App);
impl T {
    fn new(name: &str) -> T {
        let d = std::env::temp_dir().join(format!("mizan-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut t = T(App::open(&d.join("m.db"), &d.join("bk")).unwrap());
        t.ok("setup", obj! {"shop_name"=>"محل","name"=>"مدير","username"=>"admin","password"=>"secret1","currency"=>"د.ع","decimals"=>0});
        t
    }
    fn ok(&mut self, a: &str, p: Value) -> Value {
        self.0.call(a, &p).unwrap_or_else(|e| panic!("{a}: {e}"))
    }
    fn no(&mut self, a: &str, p: Value) -> String {
        match self.0.call(a, &p) {
            Ok(v) => panic!("{a} should fail, got {v}"),
            Err(e) => e,
        }
    }
    fn login(&mut self, u: &str) {
        self.ok("login", obj! {"username"=>u,"password"=>"secret1"});
    }
    fn staff(&mut self, u: &str, perms: &[&str], dep: i64) -> i64 {
        let perms: Vec<Value> = perms.iter().map(|x| Value::from(*x)).collect();
        self.ok("user_save", obj! {"name"=>u,"username"=>u,"password"=>"secret1","perms"=>perms,"department_id"=>dep}).as_i64().unwrap()
    }
    fn qty(&self, id: i64) -> i64 {
        self.0.db.int("SELECT qty FROM products WHERE id=?", &[Value::from(id)]).unwrap()
    }
    fn product(&mut self, name: &str, kind: &str, price: i64, cost: i64, qty: i64) -> i64 {
        self.ok("product_save", obj! {"name"=>name,"kind"=>kind,"price"=>price,"cost"=>cost,"qty"=>qty,"department_id"=>1,"markup"=>10}).as_i64().unwrap()
    }
}
fn arr(v: Vec<Value>) -> Value {
    Value::from(v)
}
fn n(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(|x| x.as_i64()).unwrap_or_else(|| panic!("no {k} in {v}"))
}
fn today() -> Value {
    obj! {"from"=>"2000-01-01","to"=>"2999-01-01"}
}

#[test]
fn sale_pay_return_profit() {
    let mut t = T::new("sale");
    let a = t.product("كفر", "normal", 1000, 600, 10);
    let inv = t.ok("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>3}]),"discount"=>1,"pay"=>true,"received"=>5000});
    assert_eq!((n(&inv, "total"), t.qty(a)), (2999, 7));
    let item = inv.get("items").unwrap().as_array().unwrap()[0].clone();
    let mut back = 0;
    for _ in 0..3 {
        let r = t.ok("return_save", obj! {"invoice_id"=>n(&inv,"id"),"restock"=>true,"items"=>arr(vec![obj!{"item_id"=>n(&item,"id"),"qty"=>1}])});
        back += n(&r, "total");
    }
    assert_eq!((back, t.qty(a)), (2999, 10));
    t.no("return_save", obj! {"invoice_id"=>n(&inv,"id"),"restock"=>true,"items"=>arr(vec![obj!{"item_id"=>n(&item,"id"),"qty"=>1}])});
    let r = t.ok("report", today());
    assert_eq!((n(&r, "profit"), n(&r, "drawer")), (0, 0));
    // بيع ثم إرجاع تالف: الكلفة تبقى خسارة
    let inv = t.ok("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>2}]),"pay"=>true});
    let item = inv.get("items").unwrap().as_array().unwrap()[0].clone();
    t.ok("return_save", obj! {"invoice_id"=>n(&inv,"id"),"items"=>arr(vec![obj!{"item_id"=>n(&item,"id"),"qty"=>1}])});
    let r = t.ok("report", today());
    assert_eq!((n(&r, "profit"), t.qty(a)), (1000 - 1200, 8));
}

#[test]
fn failed_sale_changes_nothing() {
    let mut t = T::new("atomic");
    let a = t.product("أ", "normal", 10, 5, 5);
    let b = t.product("ب", "normal", 10, 5, 1);
    let e = t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>2},obj!{"product_id"=>b,"qty"=>2}])});
    assert!(e.contains('ب'));
    assert_eq!((t.qty(a), t.qty(b)), (5, 1));
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>-2}])});
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>1}]),"discount"=>11});
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>1}]),"pay"=>true,"received"=>9});
    assert_eq!(t.qty(a), 5);
    assert_eq!(t.0.db.int("SELECT COUNT(*) FROM invoices", &[]).unwrap(), 0);
}

#[test]
fn pending_cancel_and_bell() {
    let mut t = T::new("pending");
    let a = t.product("أ", "normal", 10, 5, 5);
    t.staff("ali", &["pos"], 1);
    t.login("ali");
    let sale = obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>2}])};
    let i1 = t.ok("sale_create", sale.clone());
    let i2 = t.ok("sale_create", sale);
    assert_eq!(t.qty(a), 1);
    t.no("sale_pay", obj! {"id"=>n(&i1,"id")});
    t.ok("sale_cancel", obj! {"id"=>n(&i2,"id")});
    assert_eq!(t.qty(a), 3);
    t.login("admin");
    t.no("sale_pay", obj! {"id"=>n(&i2,"id")});
    t.ok("sale_pay", obj! {"id"=>n(&i1,"id")});
    t.no("sale_pay", obj! {"id"=>n(&i1,"id")});
    t.no("sale_cancel", obj! {"id"=>n(&i1,"id")});
    t.login("ali");
    let b = t.ok("notices", Value::Null);
    assert_eq!(b.get("paid").unwrap().as_array().unwrap().len(), 1);
    t.ok("notices_seen", Value::Null);
    assert_eq!(t.ok("notices", Value::Null).get("paid").unwrap().as_array().unwrap().len(), 0);
}

#[test]
fn serial_lines() {
    let mut t = T::new("serial");
    let l = t.product("خطوط", "serial", 5000, 3000, 0);
    let codes: Vec<Value> = (0..120).map(|i| Value::from(format!("89964{i:05}"))).chain([Value::from("8996400001")]).collect();
    let r = t.ok("serials_add", obj! {"product_id"=>l,"serials"=>arr(codes),"cost"=>3000});
    assert_eq!((n(&r, "added"), t.qty(l)), (120, 120));
    let f = t.ok("lookup", obj! {"code"=>"8996400007"});
    let sid = n(f.get("serial").unwrap(), "id");
    let it = obj! {"product_id"=>l,"serial_id"=>sid};
    t.no("sale_create", obj! {"items"=>arr(vec![it.clone(), it.clone()])});
    assert_eq!(t.qty(l), 120);
    let inv = t.ok("sale_create", obj! {"items"=>arr(vec![it.clone()]),"pay"=>true});
    assert_eq!(t.qty(l), 119);
    t.no("sale_create", obj! {"items"=>arr(vec![it])});
    t.no("lookup", obj! {"code"=>"8996400007"});
    // اشتراه المحل من جديد، ثم محاولة إرجاع الفاتورة القديمة للمخزن
    t.ok("purchase_save", obj! {"items"=>arr(vec![obj!{"product_id"=>l,"cost"=>2000,"serials"=>arr(vec![Value::from("8996400007")])}])});
    assert_eq!(t.qty(l), 120);
    let item = n(&inv.get("items").unwrap().as_array().unwrap()[0], "id");
    t.no("return_save", obj! {"invoice_id"=>n(&inv,"id"),"restock"=>true,"items"=>arr(vec![obj!{"item_id"=>item,"qty"=>1}])});
    assert_eq!(t.qty(l), 120);
}

#[test]
fn wallets() {
    let mut t = T::new("wallet");
    let c = t.product("آسيا", "balance", 0, 0, 100_000);
    let d2 = t.ok("department_save", obj! {"name"=>"قسم ثاني"}).as_i64().unwrap();
    let ali = t.staff("ali", &["pos", "cashier"], 1);
    let far = t.staff("far", &["pos"], d2);
    t.staff("boss", &["wallets"], 1);
    t.login("boss");
    t.no("wallet_allocate", obj! {"product_id"=>c,"user_id"=>far,"amount"=>1000});
    t.no("wallet_allocate", obj! {"product_id"=>c,"user_id"=>ali,"amount"=>200_000});
    t.ok("wallet_allocate", obj! {"product_id"=>c,"user_id"=>ali,"amount"=>30_000});
    t.no("wallet_allocate", obj! {"product_id"=>c,"user_id"=>ali,"amount"=>-31_000});
    assert_eq!(t.qty(c), 70_000);
    t.login("ali");
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>c,"amount"=>10_000}]),"pay"=>true}); // بلا ملاحظة
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>c,"amount"=>10_000,"note"=>"x","price"=>10_500}])}); // أقل من الربح
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>c,"amount"=>40_000,"note"=>"x"}])});
    let inv = t.ok("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>c,"amount"=>10_000,"note"=>"0770"}]),"pay"=>true});
    assert_eq!(n(&inv, "total"), 11_000);
    t.login("admin");
    let bal = |t: &T| t.0.db.int("SELECT balance FROM wallets WHERE user_id=?", &[Value::from(ali)]).unwrap();
    assert_eq!(bal(&t), 20_000);
    assert_eq!(n(&t.ok("report", today()), "profit"), 1000);
    let item = n(&inv.get("items").unwrap().as_array().unwrap()[0], "id");
    t.ok("return_save", obj! {"invoice_id"=>n(&inv,"id"),"restock"=>true,"items"=>arr(vec![obj!{"item_id"=>item,"qty"=>1}])});
    assert_eq!(bal(&t), 30_000);
}

#[test]
fn purchase_average_and_new() {
    let mut t = T::new("purchase");
    let a = t.product("أ", "normal", 100, 60, 10);
    let r = t.ok("purchase_save", obj! {"seller_name"=>"أحمد","items"=>arr(vec![
        obj!{"product_id"=>a,"qty"=>10,"cost"=>80},
        obj!{"new"=>obj!{"name"=>"هاتف مستعمل","kind"=>"serial","condition"=>"used","price"=>500,"department_id"=>1},"cost"=>300,"serials"=>arr(vec![Value::from("IMEI1")])}])});
    assert_eq!(n(&r, "total"), 1100);
    assert_eq!(t.0.db.int("SELECT cost FROM products WHERE id=?", &[Value::from(a)]).unwrap(), 70);
    assert_eq!(n(t.ok("lookup", obj! {"code"=>"IMEI1"}).get("product").unwrap(), "qty"), 1);
}

#[test]
fn stocktake() {
    let mut t = T::new("take");
    let a = t.product("أ", "normal", 100, 60, 10);
    let b = t.product("ب", "normal", 100, 60, 4);
    let l = t.product("خط", "serial", 100, 60, 0);
    t.ok("serials_add", obj! {"product_id"=>l,"serials"=>arr(vec!["s1".into(), "s2".into()])});
    t.ok("product_save", obj! {"id"=>a,"name"=>"أ","kind"=>"normal","barcode"=>"111","department_id"=>1,"price"=>100});
    let id = n(&t.ok("stocktake_open", obj! {"department_id"=>1}), "id");
    for _ in 0..3 { t.ok("stocktake_scan", obj! {"id"=>id,"code"=>"111"}); }
    t.ok("stocktake_scan", obj! {"id"=>id,"code"=>"s1"});
    t.no("stocktake_scan", obj! {"id"=>id,"code"=>"s1"});
    t.ok("stocktake_set", obj! {"id"=>id,"product_id"=>a,"counted"=>8});
    t.ok("stocktake_close", obj! {"id"=>id,"apply"=>true});
    assert_eq!((t.qty(a), t.qty(b), t.qty(l)), (8, 4, 1));
    t.no("stocktake_scan", obj! {"id"=>id,"code"=>"111"});
}

#[test]
fn accounts_and_permissions() {
    let mut t = T::new("users");
    let a = t.product("أ", "normal", 100, 60, 10);
    t.no("setup", obj! {"shop_name"=>"x","name"=>"x","username"=>"x","password"=>"secret1","currency"=>"x"});
    let hr = t.staff("hr", &["users"], 1);
    let cash = t.staff("cash", &["cashier"], 1);
    t.no("user_save", obj! {"id"=>1,"name"=>"m","username"=>"admin","admin"=>false}); // آخر مدير
    t.login("hr");
    t.no("user_save", obj! {"id"=>hr,"name"=>"hr","username"=>"hr","admin"=>true});
    t.no("user_save", obj! {"id"=>hr,"name"=>"hr","username"=>"hr","perms"=>arr(vec!["reports".into()])});
    t.no("user_save", obj! {"id"=>1,"name"=>"m","username"=>"admin","password"=>"hacked1"});
    t.no("user_save", obj! {"id"=>cash,"name"=>"c","username"=>"cash","password"=>"hacked1"});
    for act in ["report", "product_save", "stock_adjust", "return_save", "purchase_save", "wallets", "backup_now", "backup_restore", "settings_save", "sale_create"] {
        t.no(act, obj! {"id"=>a,"name"=>"x","delta"=>5});
    }
    let list = t.ok("products", Value::Null);
    assert!(list.as_array().unwrap()[0].get("cost").is_none());
    t.login("admin");
    t.staff("s", &["pos"], 1);
    t.login("s");
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>1,"price"=>1}])});
    t.no("sale_create", obj! {"items"=>arr(vec![obj!{"product_id"=>a,"qty"=>1}]),"discount"=>5});
    t.ok("logout", Value::Null);
    t.no("products", Value::Null);
}

#[test]
fn backup_restore_recover() {
    let mut t = T::new("backup");
    let a = t.product("أ", "normal", 100, 60, 10);
    let f = t.ok("backup_now", Value::Null);
    t.ok("stock_adjust", obj! {"id"=>a,"delta"=>5});
    assert_eq!(t.qty(a), 15);
    t.no("backup_restore", obj! {"file"=>"../m.db"});
    t.ok("backup_restore", obj! {"file"=>f});
    assert_eq!(t.qty(a), 10);
    t.no("products", Value::Null); // خرج من الحساب
    t.login("admin");
    t.ok("stock_adjust", obj! {"id"=>a,"delta"=>1});
    t.no("recover", obj! {"code"=>"0000-0000","password"=>"newpass1"});
    for _ in 0..4 { t.no("login", obj! {"username"=>"admin","password"=>"bad"}); }
    assert!(t.no("login", obj! {"username"=>"admin","password"=>"secret1"}).contains("انتظر"));
}

#[test]
fn recovery_code_works_once() {
    let d = std::env::temp_dir().join(format!("mizan-test-{}-rec", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut t = T(App::open(&d.join("m.db"), &d.join("bk")).unwrap());
    let r = t.ok("setup", obj! {"shop_name"=>"محل","name"=>"مدير","username"=>"admin","password"=>"secret1","currency"=>"د.ع"});
    let code = r.get("recovery").unwrap().as_str().unwrap().to_string();
    t.ok("logout", Value::Null);
    t.ok("recover", obj! {"code"=>code.to_lowercase(),"password"=>"newpass1"});
    t.no("recover", obj! {"code"=>code,"password"=>"newpass2"});
    t.ok("login", obj! {"username"=>"admin","password"=>"newpass1"});
}
