//! التقارير. المبيعات بتاريخ القبض، والمرتجعات بتاريخ الإرجاع.
use crate::db::R;
use crate::*;
use serde_json::Value;

impl App {
    pub(crate) fn report(&self, u: &User, p: &Value) -> R<Value> {
        u.need("reports")?;
        let (a, b) = (text(p, "from"), text(p, "to"));
        let d = || p![a.clone(), b.clone()].to_vec();
        let paid = "status='paid' AND date(paid_at) BETWEEN ? AND ?";
        let int = |sql: &str| self.db.int(sql, &d());
        let sales = int(&format!("SELECT COALESCE(SUM(total),0) FROM invoices WHERE {paid}"))?;
        let count = int(&format!("SELECT COUNT(*) FROM invoices WHERE {paid}"))?;
        let discount = int(&format!("SELECT COALESCE(SUM(discount),0) FROM invoices WHERE {paid}"))?;
        let cash = int(&format!("SELECT COALESCE(SUM(total),0) FROM invoices WHERE method='cash' AND {paid}"))?;
        let returns = int("SELECT COALESCE(SUM(total),0) FROM returns WHERE date(at) BETWEEN ? AND ?")?;
        let returns_cash = int("SELECT COALESCE(SUM(total),0) FROM returns WHERE method='cash' AND date(at) BETWEEN ? AND ?")?;
        let purchases = int("SELECT COALESCE(SUM(total),0) FROM purchases WHERE date(at) BETWEEN ? AND ?")?;
        let mut out = obj! {
            "sales" => sales, "count" => count, "discount" => discount, "cash" => cash, "card" => sales - cash,
            "returns" => returns, "purchases" => purchases, "drawer" => cash - returns_cash - purchases,
            "days" => self.db.rows(&format!("SELECT date(paid_at) day,SUM(total) total,COUNT(*) count FROM invoices WHERE {paid} GROUP BY 1 ORDER BY 1"), &d())?,
            "staff" => self.db.rows(
                &format!("SELECT u.id,u.name,COUNT(*) count,SUM(i.total) total FROM invoices i JOIN users u ON u.id=i.seller_id WHERE i.{paid} GROUP BY u.id ORDER BY total DESC"), &d())?,
            "top" => self.db.rows(
                "SELECT t.name,SUM(t.qty-t.returned) qty,SUM((t.qty-t.returned)*t.price) total FROM invoice_items t JOIN invoices i ON i.id=t.invoice_id
                 WHERE i.status='paid' AND date(i.paid_at) BETWEEN ? AND ? GROUP BY t.product_id HAVING qty>0 ORDER BY total DESC LIMIT 10", &d())?,
        };
        if u.can("cost") {
            let cost = int("SELECT COALESCE(SUM(t.qty*t.cost),0) FROM invoice_items t JOIN invoices i ON i.id=t.invoice_id WHERE i.status='paid' AND date(i.paid_at) BETWEEN ? AND ?")?;
            let back = int("SELECT COALESCE(SUM(x.cost_back),0) FROM return_items x JOIN returns r ON r.id=x.return_id WHERE date(r.at) BETWEEN ? AND ?")?;
            let stock = self.db.int(
                "SELECT COALESCE((SELECT SUM(qty*cost) FROM products WHERE active=1 AND kind='normal'),0)
                      + COALESCE((SELECT SUM(cost) FROM serials WHERE status='in_stock'),0)
                      + COALESCE((SELECT SUM(qty) FROM products WHERE active=1 AND kind='balance'),0)
                      + COALESCE((SELECT SUM(balance) FROM wallets),0)",
                p![],
            )?;
            if let Some(m) = out.as_object_mut() {
                m.insert("profit".into(), Value::from(sales - returns - cost + back));
                m.insert("stock_value".into(), Value::from(stock));
            }
        }
        Ok(out)
    }
}
