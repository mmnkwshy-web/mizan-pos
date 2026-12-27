//! الزبائن والديون.
use crate::db::R;
use crate::*;

impl App {
    /// يجد الزبون أو يضيفه. مع الهاتف: الاسم والهاتف معاً، ودونه: الاسم وحده إن لم يتكرر.
    pub(crate) fn customer(&self, name: &str, phone: &str, must: bool) -> R<Value> {
        let n = norm(name);
        let rows = self.db.rows("SELECT id,phone FROM customers WHERE norm=? ORDER BY id", p![n.clone()])?;
        if phone.is_empty() {
            match rows.len() {
                0 => {}
                1 => return Ok(gi(&rows[0], "id").into()),
                _ if must => return Err(format!("يوجد أكثر من زبون باسم «{name}». اكتب رقم الهاتف لتحديده.")),
                _ => return Ok(Value::Null),
            }
        } else if let Some(r) = rows.iter().find(|r| gs(r, "phone") == phone) {
            return Ok(gi(r, "id").into());
        } else if let [r] = rows.as_slice() {
            if gs(r, "phone").is_empty() {
                self.db.exec("UPDATE customers SET phone=? WHERE id=?", p![phone, gi(r, "id")])?;
                return Ok(gi(r, "id").into());
            }
        }
        Ok(self.db.insert("INSERT INTO customers(name,norm,phone) VALUES(?,?,?)", p![name, n, phone])?.into())
    }

    /// يسجل حركة دين ويحدث رصيد الزبون معها
    pub(crate) fn ledger(&self, u: &User, customer: i64, kind: &str, amount: i64, sale: i64, note: &str) -> R<i64> {
        self.db.exec("UPDATE customers SET balance=balance+? WHERE id=?", p![amount, customer])?;
        let sale = if sale == 0 { Value::Null } else { sale.into() };
        self.db.insert(
            "INSERT INTO ledger(at,customer_id,kind,amount,balance,sale_id,user,note) SELECT ?,id,?,?,balance,?,?,? FROM customers WHERE id=?",
            p![self.now()?, kind, amount, sale, u.name.clone(), note, customer],
        )
    }

    /// أسماء مقترحة أثناء كتابة اسم الزبون
    pub(crate) fn names(&self, p: &Value) -> R<Value> {
        let mut args = vec![];
        let w = words(&text(p, "q"), "norm", &mut args);
        if w.is_empty() {
            return Ok(Vec::<Value>::new().into());
        }
        Ok(self.db.rows(&format!("SELECT name,phone FROM customers WHERE 1=1{w} ORDER BY norm LIMIT 8"), &args)?.into())
    }

    pub(crate) fn debtors(&self, u: &User, p: &Value) -> R<Value> {
        u.need("debts")?;
        let mut args = vec![];
        let w = words(&text(p, "q"), "norm||' '||phone", &mut args);
        let page = ranged(p, "page", 0, 1_000_000, "رقم الصفحة")?;
        let mut out = self.db.one(&format!("SELECT COUNT(*) count, COALESCE(SUM(balance),0) total FROM customers WHERE balance>0{w}"), &args)?.unwrap_or(obj! {});
        let rows = self.db.rows(
            &format!("SELECT id,name,phone,balance,(SELECT MAX(at) FROM ledger WHERE customer_id=customers.id) last FROM customers WHERE balance>0{w} ORDER BY balance DESC, id LIMIT {PAGE} OFFSET {}", page * PAGE),
            &args,
        )?;
        set(&mut out, "rows", rows);
        Ok(out)
    }

    /// تسديد من زبون (pay)، أو إضافة دين يدوي (بلا pay)
    pub(crate) fn debt_change(&self, u: &User, p: &Value) -> R<Value> {
        u.need("debts")?;
        let amount = ranged(p, "amount", 1, MAX_MONEY, "المبلغ")?;
        let pay = flag(p, "pay");
        let id = if pay { num(p, "id")? } else { self.customer(&need_text(p, "name", "اسم المديون")?, &clean(&text(p, "phone")), true)?.as_i64().unwrap_or(0) };
        let c = self.db.one("SELECT balance FROM customers WHERE id=?", p![id])?.ok_or("الزبون غير موجود")?;
        if pay && amount > gi(&c, "balance") {
            return Err("المبلغ أكبر من الدين".into());
        }
        let l = if pay { self.ledger(u, id, "pay", -amount, 0, &text(p, "note"))? } else { self.ledger(u, id, "add", amount, 0, &text(p, "note"))? };
        Ok(self.db.one("SELECT l.*, c.name, c.phone FROM ledger l JOIN customers c ON c.id=l.customer_id WHERE l.id=?", p![l])?.unwrap_or(Value::Null))
    }

    fn owing(&self, id: i64) -> R<Value> {
        self.db.one("SELECT id,name,phone,balance FROM customers WHERE id=?", p![id])?.ok_or("الزبون غير موجود".into())
    }

    /// حساب المديون مع آخر حركاته
    pub(crate) fn debtor(&self, u: &User, p: &Value) -> R<Value> {
        u.need("debts")?;
        let mut c = self.owing(num(p, "id")?)?;
        let rows = self.db.rows("SELECT id,at,kind,amount,sale_id,user,note FROM ledger WHERE customer_id=? ORDER BY id DESC LIMIT 100", p![gi(&c, "id")])?;
        set(&mut c, "rows", rows);
        Ok(c)
    }

    /// تعديل الاسم والهاتف ومبلغ الدين. فرق المبلغ يُسجل كحركة تعديل ولا يُحسب نقداً مقبوضاً.
    pub(crate) fn debtor_save(&self, u: &User, p: &Value) -> R<Value> {
        u.need("debts")?;
        let c = self.owing(num(p, "id")?)?;
        let id = gi(&c, "id");
        let (name, phone) = (need_text(p, "name", "اسم المديون")?, clean(&text(p, "phone")));
        let n = norm(&name);
        if self.db.int("SELECT COUNT(*) FROM customers WHERE norm=? AND phone=? AND id<>?", p![n.clone(), phone.clone(), id])? > 0 {
            return Err("يوجد زبون آخر بنفس الاسم والهاتف".into());
        }
        self.db.exec("UPDATE customers SET name=?, norm=?, phone=? WHERE id=?", p![name, n, phone, id])?;
        let diff = ranged(p, "balance", 0, MAX_MONEY, "مبلغ الدين")? - gi(&c, "balance");
        if diff != 0 {
            self.ledger(u, id, "edit", diff, 0, "")?;
        }
        self.owing(id)
    }

    /// يُصفّر الدين فيختفي من القائمة، وتبقى فواتيره في سجل البيع
    pub(crate) fn debtor_delete(&self, u: &User, p: &Value) -> R<Value> {
        u.need("debts")?;
        let c = self.owing(num(p, "id")?)?;
        if gi(&c, "balance") > 0 {
            self.ledger(u, gi(&c, "id"), "delete", -gi(&c, "balance"), 0, "")?;
        }
        Ok(Value::Null)
    }

    /// حذف تسديد أو دين يدوي أُدخل خطأً، ويرجع الرصيد كما كان قبله
    pub(crate) fn movement_delete(&self, u: &User, p: &Value) -> R<Value> {
        u.need("debts")?;
        let l = self.db.one("SELECT id,customer_id,amount FROM ledger WHERE id=? AND kind IN ('pay','add')", p![num(p, "id")?])?.ok_or("لا يمكن حذف هذه الحركة")?;
        let c = gi(&l, "customer_id");
        if self.db.exec("UPDATE customers SET balance=balance-? WHERE id=? AND balance-?>=0", p![gi(&l, "amount"), c, gi(&l, "amount")])? == 0 {
            return Err("لا يمكن الحذف: سدد الزبون أكثر من المتبقي بعد حذف هذا الدين".into());
        }
        self.db.exec("DELETE FROM ledger WHERE id=?", p![gi(&l, "id")])?;
        self.debtor(u, &obj! {"id" => c})
    }
}
