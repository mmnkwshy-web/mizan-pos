//! طبقة رقيقة فوق SQLite: كل الاستعلامات في البرنامج تمر من هنا.
use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{params_from_iter, Connection};
use serde_json::{Map, Value};

pub type R<T> = Result<T, String>;

/// معاملات الاستعلام: `p![a, b]`
#[macro_export]
macro_rules! p {
    ($($x:expr),* $(,)?) => { &[$(serde_json::Value::from($x)),*] as &[serde_json::Value] };
}

/// كائن JSON: `obj!{"a" => 1, "b" => "x"}`
#[macro_export]
macro_rules! obj {
    ($($k:expr => $v:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut m = serde_json::Map::new();
        $( m.insert($k.to_string(), serde_json::Value::from($v)); )*
        serde_json::Value::Object(m)
    }};
}

pub struct Db {
    pub conn: Connection,
}

fn err(e: rusqlite::Error) -> String {
    format!("خطأ في قاعدة البيانات: {e}")
}

fn to_sql(v: &Value) -> Sql {
    match v {
        Value::Null => Sql::Null,
        Value::Bool(b) => Sql::Integer(*b as i64),
        Value::String(s) => Sql::Text(s.clone()),
        other => match (other.as_i64(), other.as_f64()) {
            (Some(i), _) => Sql::Integer(i),
            (None, Some(f)) => Sql::Real(f),
            _ => Sql::Text(other.to_string()),
        },
    }
}

impl Db {
    pub fn open(path: &std::path::Path) -> R<Db> {
        let conn = Connection::open(path).map_err(err)?;
        Ok(Db { conn })
    }

    pub fn memory() -> R<Db> {
        Ok(Db { conn: Connection::open_in_memory().map_err(err)? })
    }

    pub fn batch(&self, sql: &str) -> R<()> {
        self.conn.execute_batch(sql).map_err(err)
    }

    pub fn rows(&self, sql: &str, params: &[Value]) -> R<Vec<Value>> {
        let mut st = self.conn.prepare_cached(sql).map_err(err)?;
        let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
        let args: Vec<Sql> = params.iter().map(to_sql).collect();
        let mut rows = st.query(params_from_iter(args)).map_err(err)?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().map_err(err)? {
            let mut m = Map::new();
            for (i, n) in names.iter().enumerate() {
                let v = match row.get_ref(i).map_err(err)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(x) => Value::from(x),
                    ValueRef::Real(x) => Value::from(x),
                    ValueRef::Text(b) | ValueRef::Blob(b) => {
                        Value::from(String::from_utf8_lossy(b).to_string())
                    }
                };
                m.insert(n.clone(), v);
            }
            out.push(Value::Object(m));
        }
        Ok(out)
    }

    pub fn one(&self, sql: &str, params: &[Value]) -> R<Option<Value>> {
        Ok(self.rows(sql, params)?.into_iter().next())
    }

    /// أول خلية كرقم صحيح (صفر إن لم توجد)
    pub fn int(&self, sql: &str, params: &[Value]) -> R<i64> {
        let row = self.one(sql, params)?;
        Ok(row
            .and_then(|r| r.as_object().and_then(|m| m.iter().next().and_then(|(_, v)| v.as_i64())))
            .unwrap_or(0))
    }

    pub fn exec(&self, sql: &str, params: &[Value]) -> R<usize> {
        let args: Vec<Sql> = params.iter().map(to_sql).collect();
        self.conn.execute(sql, params_from_iter(args)).map_err(err)
    }

    pub fn insert(&self, sql: &str, params: &[Value]) -> R<i64> {
        self.exec(sql, params)?;
        Ok(self.conn.last_insert_rowid())
    }
}
