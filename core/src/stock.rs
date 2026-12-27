//! المواد والمخزن والبحث.
use crate::db::R;
use crate::*;

impl App {
    /// بحث صفحة البيع والشراء: مطابقة الباركود تماماً أولاً، وإلا فقائمة قصيرة
    pub(crate) fn find(&self, u: &User, p: &Value) -> R<Value> {
        let cost = if u.can("buy") || u.can("stock") { "cost" } else { "0 cost" };
        let q = clean(&text(p, "q"));
        if q.is_empty() {
            return Ok(obj! {"exact" => Value::Null, "list" => Vec::<Value>::new()});
        }
        let cols = format!("id,name,COALESCE(barcode,'') barcode,price,{cost},qty");
        let exact = self.db.one(&format!("SELECT {cols} FROM products WHERE barcode=?"), p![q.clone()])?;
        let mut rows = vec![];
        if exact.is_none() && !flag(p, "exact") {
            let mut args = vec![];
            let w = words(&q, "norm", &mut args);
            rows = self.db.rows(&format!("SELECT {cols} FROM products WHERE active=1{w} ORDER BY norm LIMIT 12"), &args)?;
        }
        Ok(obj! {"exact" => exact.unwrap_or(Value::Null), "list" => rows})
    }

    /// اختصارات صفحة البيع، بالسعر الحالي لكل مادة. المادة المحذوفة لا تظهر.
    pub(crate) fn shortcuts(&self) -> R<Value> {
        Ok(self.db.rows("SELECT p.id,p.name,COALESCE(p.barcode,'') barcode,p.price,p.qty,s.label FROM shortcuts s JOIN products p ON p.id=s.product_id WHERE p.active=1 ORDER BY s.pos", p![])?.into())
    }

    pub(crate) fn shortcuts_save(&self, p: &Value) -> R<Value> {
        let items = list(p, "items");
        if items.len() > 60 {
            return Err("60 اختصاراً كحد أقصى".into());
        }
        self.db.exec("DELETE FROM shortcuts", p![])?;
        for (n, i) in items.iter().enumerate() {
            let label: String = text(i, "label").chars().take(40).collect();
            self.db.exec("INSERT OR IGNORE INTO shortcuts(pos,product_id,label) SELECT ?,id,? FROM products WHERE id=? AND active=1", p![n as i64, label, num(i, "id")?])?;
        }
        self.shortcuts()
    }

    pub(crate) fn products(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stock")?;
        let mut args = vec![];
        let mut w = words(&text(p, "q"), "norm", &mut args);
        if flag(p, "low") {
            w.push_str(" AND qty<=min_qty");
        }
        let page = ranged(p, "page", 0, 1_000_000, "رقم الصفحة")?;
        let sums = if u.admin { ", COALESCE(SUM(MAX(qty,0)),0) pieces, COALESCE(SUM(MAX(qty,0)*cost),0) cost, COALESCE(SUM(MAX(qty,0)*price),0) price" } else { "" };
        let mut out = self.db.one(&format!("SELECT COUNT(*) count{sums} FROM products WHERE active=1{w}"), &args)?.unwrap_or(obj! {});
        let rows = self.db.rows(
            &format!("SELECT id,name,COALESCE(barcode,'') barcode,price,cost,qty,min_qty FROM products WHERE active=1{w} ORDER BY norm LIMIT {PAGE} OFFSET {}", page * PAGE),
            &args,
        )?;
        set(&mut out, "rows", rows);
        Ok(out)
    }

    /// باركود داخلي من 8 أرقام يبدأ بـ 2 (المجال المخصص للاستعمال داخل المحل)
    fn new_code(&self) -> R<String> {
        let mut n = self.setting("code_seq")?.parse::<i64>().unwrap_or(20_000_000);
        loop {
            n += 1;
            if self.db.int("SELECT COUNT(*) FROM products WHERE barcode=?", p![n.to_string()])? == 0 {
                break;
            }
        }
        self.set_setting("code_seq", &n.to_string())?;
        Ok(n.to_string())
    }

    /// يضيف مادة جديدة أو يعدل بياناتها، ويعيد (المعرف، الباركود). الباركود الفارغ يولّد تلقائياً.
    pub(crate) fn put_product(&self, id: i64, name: &str, code: &str, price: i64, cost: i64, qty: i64, min: i64) -> R<(i64, String)> {
        let code: String = clean(code).chars().filter(|c| !c.is_whitespace()).collect();
        if code.len() > 60 || !code.is_ascii() {
            return Err(format!("الباركود «{code}» غير صالح. استعمل أرقاماً وأحرفاً إنكليزية فقط."));
        }
        let code = if code.is_empty() { self.new_code()? } else { code };
        if let Some(o) = self.db.one("SELECT name FROM products WHERE barcode=? AND id<>?", p![code.clone(), id])? {
            return Err(format!("الباركود {code} مسجل للمادة «{}»", gs(&o, "name")));
        }
        let n = norm(&format!("{name} {code}"));
        if id == 0 {
            let id = self.db.insert("INSERT INTO products(name,barcode,norm,price,cost,qty,min_qty) VALUES(?,?,?,?,?,?,?)", p![name, code.clone(), n, price, cost, qty, min])?;
            return Ok((id, code));
        }
        if self.db.exec("UPDATE products SET name=?,barcode=?,norm=?,price=?,cost=?,qty=?,min_qty=? WHERE id=? AND active=1", p![name, code.clone(), n, price, cost, qty, min, id])? == 0 {
            return Err("المادة غير موجودة".into());
        }
        Ok((id, code))
    }

    pub(crate) fn product_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stock")?;
        let (id, name) = (num(p, "id")?, need_text(p, "name", "اسم المادة")?);
        let (price, cost) = (ranged(p, "price", 0, MAX_MONEY, "سعر البيع")?, ranged(p, "cost", 0, MAX_MONEY, "سعر الشراء")?);
        let (qty, min) = (ranged(p, "qty", -MAX_QTY, MAX_QTY, "العدد")?, ranged(p, "min_qty", 0, MAX_QTY, "حد التنبيه")?);
        let (id, code) = self.put_product(id, &name, &text(p, "barcode"), price, cost, qty, min)?;
        Ok(obj! {"id" => id, "barcode" => code, "name" => name, "price" => price})
    }

    /// تختفي من المخزن ويتحرر باركودها، وتبقى في الفواتير القديمة
    pub(crate) fn product_delete(&self, u: &User, p: &Value) -> R<Value> {
        u.need("stock")?;
        self.db.exec("UPDATE products SET active=0, barcode=NULL WHERE id=?", p![num(p, "id")?])?;
        Ok(Value::Null)
    }
}
