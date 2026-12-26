use pos_core::{net::Device, obj, App};
use serde_json::Value;

struct T(App, String);
fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mizan2-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn setup() -> Value {
    obj! {"store_name"=>"محل","name"=>"مدير","username"=>"admin","password"=>"secret1","currency"=>"د.ع","decimals"=>0}
}
impl T {
    fn new(name: &str) -> T {
        let d = dir(name);
        let mut t = T(App::open(&d.join("m.db"), &d.join("bk")).unwrap(), String::new());
        t.1 = s(&t.ok("setup", setup()), "token");
        t
    }
    fn ok(&mut self, a: &str, p: Value) -> Value {
        self.0.call(&self.1, a, &p, false).unwrap_or_else(|e| panic!("{a}: {e}"))
    }
    fn no(&mut self, a: &str, p: Value) -> String {
        match self.0.call(&self.1, a, &p, false) {
            Ok(v) => panic!("{a} should fail, got {v}"),
            Err(e) => {
                assert!(!e.contains("قاعدة البيانات"), "{a}: {e}");
                e
            }
        }
    }
    fn login(&mut self, u: &str) {
        self.1 = s(&self.ok("login", obj! {"username"=>u,"password"=>"secret1"}), "token");
    }
    fn staff(&mut self, u: &str, perms: &[&str], depts: &[i64]) -> i64 {
        let perms: Vec<Value> = perms.iter().map(|x| Value::from(*x)).collect();
        let depts: Vec<Value> = depts.iter().map(|x| Value::from(*x)).collect();
        self.ok("account_save", obj! {"name"=>u,"username"=>u,"password"=>"secret1","perms"=>perms,"depts"=>depts}).as_i64().unwrap()
    }
    fn mat(&mut self, name: &str, sell: i64, buy: i64, stock: i64, cur: &str) -> i64 {
        n(&self.ok("product_save", obj! {"name"=>name,"sell"=>sell,"buy"=>buy,"stock"=>stock,"cur"=>cur,"department_id"=>1}), "id")
    }
    fn q(&self, sql: &str) -> i64 {
        self.0.db.int(sql, &[]).unwrap()
    }
    fn sell(&mut self, items: Vec<Value>) -> i64 {
        n(&self.ok("checkout", obj! {"items"=>items}), "id")
    }
}
fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or_else(|| panic!("no {k} in {v}")).to_string()
}
fn n(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(|x| x.as_i64()).unwrap_or_else(|| panic!("no {k} in {v}"))
}
fn g<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap()
}
fn a(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}

#[test]
fn sale_reserve_confirm_return_shift() {
    let mut t = T::new("sale");
    let x = t.mat("كفر", 8000, 3000, 10, "main");
    let y = t.mat("هاتف", 35000, 30000, 2, "usd");
    t.ok("product_save", obj! {"id"=>x,"name"=>"كفر","sell"=>8000,"buy"=>3000,"stock"=>10,"department_id"=>1,"extra"=>vec![obj!{"label"=>"جملة","price"=>7000}]});
    t.no("checkout", obj! {"items"=>vec![obj!{"id"=>x,"qty"=>1,"price"=>9000}]});
    t.no("checkout", obj! {"items"=>vec![obj!{"id"=>x,"qty"=>1,"list"=>6000}]});
    t.no("checkout", obj! {"items"=>vec![obj!{"id"=>x,"qty"=>2}, obj!{"id"=>y,"qty"=>3}]});
    assert_eq!(t.q("SELECT SUM(reserved) FROM products"), 0);
    let i = t.sell(vec![obj! {"id"=>x,"qty"=>3,"list"=>7000,"price"=>6500}, obj! {"id"=>y,"qty"=>1}]);
    assert_eq!((t.q("SELECT stock FROM products WHERE id=1"), t.q("SELECT reserved FROM products WHERE id=1")), (10, 3));
    let p = t.ok("pending", Value::Null);
    let it = a(g(&a(&p)[0], "items"))[0].clone();
    t.ok("item_remove", obj! {"id"=>n(&it,"id"),"qty"=>1});
    t.no("confirm", obj! {"id"=>i,"main"=>19500,"usd"=>35000});
    let inv = t.ok("confirm", obj! {"id"=>i,"main"=>13000,"usd"=>35000,"received"=>15000});
    assert_eq!((n(&inv, "main"), n(&inv, "usd")), (13000, 35000));
    t.no("confirm", obj! {"id"=>i});
    assert_eq!((t.q("SELECT stock FROM products WHERE id=1"), t.q("SELECT reserved FROM products WHERE id=1")), (8, 0));
    t.ok("return_save", obj! {"sale_id"=>n(&it,"id"),"qty"=>1,"reason"=>"عيب"});
    t.no("return_save", obj! {"sale_id"=>n(&it,"id"),"qty"=>2});
    t.ok("purchase_save", obj! {"drawer"=>true,"items"=>vec![obj!{"product_id"=>x,"qty"=>9,"cost"=>4000}]});
    assert_eq!((t.q("SELECT stock FROM products WHERE id=1"), t.q("SELECT buy FROM products WHERE id=1")), (18, 3500));
    let c = t.ok("customers", Value::Null);
    let r = &a(g(&c, "rows"))[0];
    assert_eq!((n(r, "main"), n(r, "ret_main")), (13000, 6500));
    let d = t.ok("shift_open", Value::Null);
    assert_eq!((n(g(&d, "in"), "main"), n(g(&d, "out"), "main"), n(g(&d, "in"), "usd")), (13000, 42500, 35000));
    let sh = t.ok("shift_close", obj! {"counted_main"=>100});
    t.no("shift_close", Value::Null);
    let d = t.ok("shift", obj! {"id"=>sh});
    assert_eq!((a(g(&d, "invoices")).len(), a(g(&d, "returns")).len(), a(g(&d, "purchases")).len()), (1, 1, 1));
    assert_eq!(a(g(&t.ok("shifts", Value::Null), "rows")).len(), 1);
    let l = t.ok("sales_log", obj! {"dept"=>1});
    assert_eq!((n(&a(g(&l, "rows"))[0], "main"), n(&a(g(&l, "rows"))[0], "profit_main")), (6500, 3500));
    t.no("purchase_cancel", obj! {"id"=>1}); // داخل وردية مغلقة
}

#[test]
fn cancel_and_bell_and_rid() {
    let mut t = T::new("cancel");
    let x = t.mat("أ", 10, 5, 5, "main");
    t.staff("ali", &["sell"], &[1]);
    t.login("ali");
    let p = obj! {"rid"=>"r1","items"=>vec![obj!{"id"=>x,"qty"=>2}]};
    let i1 = t.ok("checkout", p.clone());
    assert_eq!(n(&t.ok("checkout", p), "id"), n(&i1, "id"));
    assert_eq!(t.q("SELECT reserved FROM products"), 2);
    let i2 = t.sell(vec![obj! {"id"=>x,"qty"=>3}]);
    t.no("checkout", obj! {"items"=>vec![obj!{"id"=>x,"qty"=>1}]});
    t.no("cancel", obj! {"id"=>i2});
    t.login("admin");
    t.no("product_delete", obj! {"id"=>x});
    t.ok("cancel", obj! {"id"=>i2});
    t.no("confirm", obj! {"id"=>i2});
    t.ok("confirm", obj! {"id"=>n(&i1,"id")});
    assert_eq!((t.q("SELECT stock FROM products"), t.q("SELECT reserved FROM products")), (3, 0));
    t.login("ali");
    assert_eq!(n(&t.ok("pulse", Value::Null), "unread"), 2);
    assert_eq!(a(&t.ok("bell", Value::Null)).len(), 2);
    t.ok("bell_read", Value::Null);
    assert_eq!(n(&t.ok("pulse", Value::Null), "unread"), 0);
}

#[test]
fn debts() {
    let mut t = T::new("debt");
    let x = t.mat("أ", 1000, 5, 5, "main");
    t.no("checkout", obj! {"method"=>"credit","items"=>vec![obj!{"id"=>x,"qty"=>2}]});
    let i = t.ok("checkout", obj! {"method"=>"credit","customer"=>"حسن","phone"=>"٠٧٧٠","items"=>vec![obj!{"id"=>x,"qty"=>2},obj!{"id"=>x,"qty"=>1,"price"=>500}]});
    t.ok("confirm", obj! {"id"=>n(&i,"id")});
    assert_eq!(n(g(&t.ok("debts", Value::Null), "total"), "main"), 2500);
    t.no("debt_pay", obj! {"name"=>"حسن","phone"=>"0770","amount"=>2501});
    t.no("debt_pay", obj! {"name"=>"حسن","phone"=>"0770","amount"=>1,"cur"=>"usd"});
    t.ok("debt_pay", obj! {"name"=>" حسن ","phone"=>"0770","amount"=>2200,"drawer"=>true});
    assert_eq!(n(&a(g(&t.ok("debts", Value::Null), "rows"))[0], "main"), 300);
    assert_eq!(n(g(&t.ok("shift_open", Value::Null), "in"), "main"), 2200);
    assert_eq!(a(g(&t.ok("debt_person", obj! {"name"=>"حسن","phone"=>"0770"}), "items")).len(), 2);
}

#[test]
fn lines_and_damaged() {
    let mut t = T::new("lines");
    let d = t.ok("department_save", obj! {"name"=>"الخطوط","is_lines"=>true}).as_i64().unwrap();
    let l = n(&t.ok("product_save", obj! {"name"=>"خط","sell"=>5000,"buy"=>3000,"department_id"=>d}), "id");
    let codes: Vec<Value> = (0..150).map(|i| Value::from(format!("8996{i:04}"))).chain(["٨٩٩٦0001".into()]).collect();
    let r = t.ok("serials_add", obj! {"product_id"=>l,"serials"=>codes});
    assert_eq!((n(&r, "added"), a(g(&r, "dups")).len(), t.q("SELECT stock FROM products")), (150, 1, 150));
    let it = |c: &str| obj! {"id"=>l,"serial"=>c};
    t.no("checkout", obj! {"items"=>vec![it("89960005"), it("89960005")]});
    t.no("checkout", obj! {"items"=>vec![it("x")]});
    let i = t.sell(vec![it("89960005"), it("89960006")]);
    t.no("checkout", obj! {"items"=>vec![it("89960005")]});
    t.ok("item_remove", obj! {"id"=>1,"qty"=>1});
    t.ok("confirm", obj! {"id"=>i});
    assert_eq!(t.q("SELECT COUNT(*) FROM serials WHERE status='in_stock'"), 149);
    t.ok("return_save", obj! {"sale_id"=>2,"qty"=>1});
    assert_eq!((t.q("SELECT COUNT(*) FROM serials WHERE status='in_stock'"), t.q("SELECT stock FROM products")), (150, 150));
    t.no("damaged_move", obj! {"product_id"=>l,"reason"=>"كسر"});
    t.ok("damaged_move", obj! {"product_id"=>l,"reason"=>"كسر","serial"=>"89960009"});
    assert_eq!((t.q("SELECT stock FROM products"), t.q("SELECT damaged FROM products")), (149, 1));
    t.ok("damaged_move", obj! {"product_id"=>l,"reason"=>"تصليح","serial"=>"89960009","dir"=>"restore"});
    t.ok("damaged", Value::Null);
    assert_eq!(n(&a(&t.ok("lines", Value::Null))[0], "in_stock"), 150);
    assert_eq!(a(&t.ok("serials", obj! {"q"=>"0006"})).len(), 1);
    t.no("department_save", obj! {"id"=>d,"do"=>"lines"});
    t.ok("serial_delete", obj! {"id"=>1});
    assert_eq!(t.q("SELECT stock FROM products"), 149);
    let p = t.ok("pos", obj! {"lines"=>true});
    assert_eq!(a(g(&p, "serials")).len(), 149);
}

#[test]
fn balances() {
    let mut t = T::new("bal");
    let c = t.ok("balance_action", obj! {"do"=>"create","name"=>"شحن","department_id"=>1,"amount"=>100_000,"markup"=>1050}).as_i64().unwrap();
    let d2 = t.ok("department_save", obj! {"name"=>"ثاني"}).as_i64().unwrap();
    let ali = t.staff("ali", &["sell"], &[1]);
    let far = t.staff("far", &["sell"], &[d2]);
    t.no("balance_action", obj! {"do"=>"allocate","id"=>c,"user_id"=>far,"amount"=>10});
    t.no("balance_action", obj! {"do"=>"allocate","id"=>c,"user_id"=>ali,"amount"=>100_001});
    t.ok("balance_action", obj! {"do"=>"allocate","id"=>c,"user_id"=>ali,"amount"=>30_000});
    t.no("balance_action", obj! {"do"=>"withdraw","id"=>c,"user_id"=>ali,"amount"=>30_001});
    t.no("account_state", obj! {"id"=>ali,"delete"=>true});
    t.login("ali");
    t.no("sell_balance", obj! {"id"=>c,"amount"=>100});
    t.no("sell_balance", obj! {"id"=>c,"amount"=>30_001,"note"=>"x"});
    let r = t.ok("sell_balance", obj! {"id"=>c,"amount"=>10_000,"note"=>"0770"});
    assert_eq!(n(&r, "price"), 11_050);
    let r2 = t.ok("sell_balance", obj! {"id"=>c,"amount"=>5_000,"note"=>"0770"});
    t.login("admin");
    t.ok("cancel", obj! {"id"=>n(&r2,"id")});
    t.ok("confirm", obj! {"id"=>n(&r,"id")});
    let b = t.ok("balances", Value::Null);
    let w = &a(&b)[0];
    assert_eq!((n(w, "pool"), n(w, "balance"), n(w, "sold"), n(w, "profit"), n(w, "held")), (70_000, 20_000, 10_000, 1050, 0));
    assert_eq!(a(&t.ok("balance_ledger", Value::Null)).len(), 5);
    t.no("balance_action", obj! {"do"=>"delete","id"=>c});
}

#[test]
fn purchases_used_and_cancel() {
    let mut t = T::new("pur");
    let x = t.mat("هاتف", 500, 300, 1, "usd");
    let p = t.ok("purchase_save", obj! {"rid"=>"z","seller"=>"محمد","items"=>vec![
        obj!{"product_id"=>x,"qty"=>1,"cost"=>200,"used"=>true,"sell"=>250,"imei"=>"٣٥٦"},
        obj!{"name"=>"سماعة","department_id"=>1,"qty"=>2,"cost"=>10,"sell"=>20}]});
    assert_eq!(t.ok("purchase_save", obj! {"rid"=>"z","items"=>vec![obj!{"product_id"=>x,"qty"=>1,"cost"=>1}]}), p);
    assert_eq!(t.q("SELECT stock FROM products WHERE name='هاتف (مستعمل)' AND cur='usd' AND sell=250"), 1);
    assert_eq!(a(&t.ok("purchases", obj! {"q"=>"356"})).len(), 1);
    t.ok("purchase", obj! {"id"=>p.clone()});
    t.ok("purchase_cancel", obj! {"id"=>p});
    assert_eq!(t.q("SELECT SUM(stock) FROM products"), 1);
    t.ok("purchase_data", Value::Null);
}

#[test]
fn stocktake() {
    let mut t = T::new("take");
    let x = t.mat("أ", 10, 5, 10, "main");
    t.mat("ب", 10, 5, 4, "main");
    let sh = t.ok("stocktake_save", obj! {"dept"=>1,"items"=>vec![obj!{"id"=>x,"actual"=>8}]});
    let i = t.sell(vec![obj! {"id"=>x,"qty"=>3}]);
    t.ok("confirm", obj! {"id"=>i});
    t.ok("sheet_apply", obj! {"id"=>sh.clone()});
    assert_eq!((t.q("SELECT stock FROM products WHERE id=1"), t.q("SELECT stock FROM products WHERE id=2")), (5, 4));
    t.no("sheet_apply", obj! {"id"=>sh});
    t.ok("sheets", Value::Null);
}

#[test]
fn permissions_departments_materials() {
    let mut t = T::new("perm");
    let d2 = t.ok("department_save", obj! {"name"=>"ثاني"}).as_i64().unwrap();
    let x = t.mat("أ", 10, 5, 10, "main");
    t.no("setup", setup());
    let img = "data:image/png;base64,AAAA";
    t.ok("product_save", obj! {"id"=>x,"name"=>"أ","sell"=>10,"stock"=>10,"department_id"=>1,"image"=>img});
    assert_eq!(s(&t.ok("images", obj! {"ids"=>vec![x]}), "1"), img);
    t.staff("far", &["sell"], &[d2]);
    let zero = t.staff("zero", &[], &[]);
    t.login("far");
    assert_eq!(a(g(&t.ok("pos", Value::Null), "products")).len(), 0);
    t.no("checkout", obj! {"items"=>vec![obj!{"id"=>x,"qty"=>1}]});
    t.login("zero");
    for act in ["accounts", "account_save", "account_state", "network", "network_save", "backup_now", "backup_list", "backup_restore", "reset", "settings_save", "department_save",
        "materials", "product", "product_save", "product_delete", "inventory", "lines", "serials", "serials_add", "serial_delete", "damaged", "damaged_move", "stocktake", "stocktake_save",
        "sheets", "sheet", "sheet_apply", "balances", "balance_ledger", "balance_action", "pos", "checkout", "sell_balance", "pending", "confirm", "cancel", "item_remove", "cashier_note",
        "returnable", "return_save", "returns", "shift_open", "shift_close", "shifts", "shift", "customers", "customer_invoices", "debts", "debt_person", "debt_pay", "purchase_data",
        "purchase_save", "purchase", "purchases", "purchase_cancel", "sales_log"] {
        let e = t.no(act, obj! {"id"=>1,"name"=>"x","department_id"=>1,"word"=>"RESET"});
        assert!(e.contains("صلاحية") || e.contains("للمدير"), "{act}: {e}");
    }
    let old = t.1.clone();
    t.login("admin");
    t.no("account_state", obj! {"id"=>1});
    t.ok("account_state", obj! {"id"=>zero});
    assert!(t.0.call(&old, "pulse", &Value::Null, false).is_err());
    t.ok("materials", obj! {"q"=>"أ"});
    t.ok("inventory", Value::Null);
    t.ok("department_save", obj! {"id"=>1,"do"=>"delete"});
    assert_eq!(t.q("SELECT department_id FROM products"), d2);
    t.ok("reset", obj! {"word"=>"RESET"});
    assert_eq!((t.q("SELECT COUNT(*) FROM products"), t.q("SELECT COUNT(*) FROM users")), (0, 1));
}

#[test]
fn backup_and_recover() {
    let mut t = T::new("bk");
    t.mat("أ", 10, 5, 10, "main");
    let f = t.ok("backup_now", Value::Null);
    t.mat("ب", 10, 5, 10, "main");
    t.no("backup_restore", obj! {"file"=>"../m.db"});
    t.ok("backup_restore", obj! {"file"=>f});
    assert_eq!(t.q("SELECT COUNT(*) FROM products"), 1);
    t.no("pulse", Value::Null);
    for _ in 0..5 { t.no("login", obj! {"username"=>"admin","password"=>"bad"}); }
    assert!(t.no("login", obj! {"username"=>"Admin","password"=>"secret1"}).contains("انتظر"));
    let d = dir("rec");
    let mut t = T(App::open(&d.join("m.db"), &d.join("bk")).unwrap(), String::new());
    let c = s(&t.ok("setup", setup()), "recovery");
    t.ok("recover", obj! {"code"=>c.to_lowercase(),"password"=>"newpass"});
    t.no("recover", obj! {"code"=>c,"password"=>"newpass"});
    t.ok("login", obj! {"username"=>"admin","password"=>"newpass"});
}

#[test]
fn two_computers() {
    let (d1, d2) = (dir("net1"), dir("net2"));
    let port = 40000 + (std::process::id() % 20000) as u16;
    let main = Device::open(&d1, &d1.join("bk"), port).unwrap();
    let tok = s(&main.call("", "setup", &setup()).unwrap(), "token");
    let m = |act: &str, p: Value| main.call(&tok, act, &p);
    let pid = n(&m("product_save", obj! {"name"=>"أ","sell"=>1000,"stock"=>5,"department_id"=>1}).unwrap(), "id");
    m("account_save", obj! {"name"=>"علي","username"=>"ali","password"=>"secret1","perms"=>vec![Value::from("sell")]}).unwrap();
    let pc = Device::open(&d2, &d2.join("bk"), port).unwrap();
    let code = s(&m("network", Value::Null).unwrap(), "code");
    let to = |c: &str| obj! {"addr"=>"127.0.0.1","code"=>c};
    assert!(pc.call("", "device_connect", &to(&code)).is_err()); // الشبكة متوقفة
    let v = m("network_save", obj! {"on"=>true}).unwrap();
    assert_eq!(s(&v, "error"), "");
    assert!(pc.call("", "device_connect", &to("AAAA-AAAA-AAAA-AAAA")).unwrap_err().contains("غير صحيح"));
    pc.call("", "device_connect", &to(&code.to_lowercase())).unwrap();
    // يبقى مربوطاً بعد إعادة التشغيل
    drop(pc);
    let pc = Device::open(&d2, &d2.join("bk"), port).unwrap();
    let b = pc.call("", "boot", &Value::Null).unwrap();
    assert_eq!((s(&b, "client"), s(g(&b, "settings"), "store_name")), ("127.0.0.1".into(), "محل".into()));
    let ali = s(&pc.call("", "login", &obj! {"username"=>"ali","password"=>"secret1"}).unwrap(), "token");
    for act in ["reset", "recover", "network", "backup_list", "setup"] {
        assert!(pc.call(&tok, act, &obj! {"word"=>"RESET"}).unwrap_err().contains("الرئيسية"));
    }
    // بائعان على جهازين يتسابقان على آخر القطع: يُباع 5 فقط
    std::thread::scope(|x| {
        let h: Vec<_> = (0..12)
            .map(|i| {
                let (pc, main, ali, tok) = (&pc, &main, &ali, &tok);
                x.spawn(move || {
                    let p = obj! {"items"=>vec![obj!{"id"=>pid,"qty"=>1}]};
                    if i % 2 == 0 { pc.call(ali, "checkout", &p) } else { main.call(tok, "checkout", &p) }.is_ok()
                })
            })
            .collect();
        assert_eq!(h.into_iter().map(|h| h.join().unwrap()).filter(|x| *x).count(), 5);
    });
    assert_eq!(a(&m("pending", Value::Null).unwrap()).len(), 5);
    // رمز جديد يفصل الأجهزة القديمة
    m("network_save", obj! {"new_code"=>true}).unwrap();
    assert!(pc.call(&ali, "pulse", &Value::Null).unwrap_err().contains("رمز الربط"));
    m("network_save", obj! {"on"=>false}).unwrap();
    assert!(pc.call(&ali, "pulse", &Value::Null).unwrap_err().contains("لا يوجد اتصال"));
    pc.call("", "device_disconnect", &Value::Null).unwrap();
    assert_eq!(g(&pc.call("", "boot", &Value::Null).unwrap(), "ready"), &Value::from(false));
}
