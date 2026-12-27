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

    pub(crate) fn debt_log(&self, u: &User, p: &Value) -> R<Value> {
        u.need("debts")?;
        let mut args = vec![];
        let mut w = period(p, "l.at", &mut args);
        let customer = num(p, "customer")?;
        if customer > 0 {
            w.push_str(" AND l.customer_id=?");
            args.push(customer.into());
        }
        w.push_str(&words(&text(p, "q"), "c.norm||' '||c.phone", &mut args));
        let page = ranged(p, "page", 0, 1_000_000, "رقم الصفحة")?;
        let from = format!("FROM ledger l JOIN customers c ON c.id=l.customer_id WHERE 1=1{w}");
        let mut out = self
            .db
            .one(&format!("SELECT COUNT(*) count, COALESCE(SUM(CASE WHEN l.kind='pay' THEN -l.amount ELSE 0 END),0) paid, COALESCE(SUM(CASE WHEN l.amount>0 THEN l.amount ELSE 0 END),0) added {from}"), &args)?
            .unwrap_or(obj! {});
        set(&mut out, "rows", self.db.rows(&format!("SELECT l.*, c.name, c.phone {from} ORDER BY l.id DESC LIMIT {PAGE} OFFSET {}", page * PAGE), &args)?);
        Ok(out)
    }
}
