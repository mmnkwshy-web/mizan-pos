CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS departments (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, active INTEGER NOT NULL DEFAULT 1);
CREATE TABLE IF NOT EXISTS users (
  id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE COLLATE NOCASE, name TEXT NOT NULL,
  salt TEXT NOT NULL, hash TEXT NOT NULL, admin INTEGER NOT NULL DEFAULT 0, perms TEXT NOT NULL DEFAULT '',
  department_id INTEGER REFERENCES departments(id), active INTEGER NOT NULL DEFAULT 1);
-- الأسعار بأصغر وحدة للعملة. للصنف من نوع balance تكون qty هي رصيد الخزنة غير الموزع.
CREATE TABLE IF NOT EXISTS products (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, barcode TEXT UNIQUE, department_id INTEGER REFERENCES departments(id),
  kind TEXT NOT NULL DEFAULT 'normal' CHECK (kind IN ('normal','serial','balance')),
  condition TEXT NOT NULL DEFAULT 'new' CHECK (condition IN ('new','used')),
  cost INTEGER NOT NULL DEFAULT 0, price INTEGER NOT NULL DEFAULT 0,
  markup_type TEXT NOT NULL DEFAULT 'percent' CHECK (markup_type IN ('percent','fixed')), markup INTEGER NOT NULL DEFAULT 0,
  qty INTEGER NOT NULL DEFAULT 0 CHECK (qty >= 0), min_qty INTEGER NOT NULL DEFAULT 0,
  active INTEGER NOT NULL DEFAULT 1);
CREATE TABLE IF NOT EXISTS customers (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, phone TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '',
  active INTEGER NOT NULL DEFAULT 1);
CREATE TABLE IF NOT EXISTS invoices (
  id INTEGER PRIMARY KEY, status TEXT NOT NULL CHECK (status IN ('pending','paid','cancelled')),
  seller_id INTEGER NOT NULL REFERENCES users(id), cashier_id INTEGER REFERENCES users(id),
  customer_id INTEGER REFERENCES customers(id), subtotal INTEGER NOT NULL, discount INTEGER NOT NULL DEFAULT 0,
  total INTEGER NOT NULL, received INTEGER NOT NULL DEFAULT 0, method TEXT NOT NULL DEFAULT 'cash',
  note TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, paid_at TEXT, seller_seen INTEGER NOT NULL DEFAULT 1);
CREATE INDEX IF NOT EXISTS ix_inv_status ON invoices(status, paid_at);
CREATE TABLE IF NOT EXISTS invoice_items (
  id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL REFERENCES invoices(id), product_id INTEGER NOT NULL REFERENCES products(id),
  kind TEXT NOT NULL, name TEXT NOT NULL, serial_id INTEGER, serial TEXT NOT NULL DEFAULT '',
  qty INTEGER NOT NULL, price INTEGER NOT NULL, cost INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '',
  returned INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS ix_items_inv ON invoice_items(invoice_id);
CREATE TABLE IF NOT EXISTS serials (
  id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id), serial TEXT NOT NULL UNIQUE,
  cost INTEGER NOT NULL DEFAULT 0, price INTEGER, status TEXT NOT NULL DEFAULT 'in_stock'
    CHECK (status IN ('in_stock','sold','removed','missing','damaged')),
  item_id INTEGER, added_at TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS ix_serials ON serials(product_id, status);
CREATE TABLE IF NOT EXISTS returns (
  id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL REFERENCES invoices(id), user_id INTEGER NOT NULL REFERENCES users(id),
  total INTEGER NOT NULL, method TEXT NOT NULL, restock INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '', at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS return_items (
  id INTEGER PRIMARY KEY, return_id INTEGER NOT NULL REFERENCES returns(id), item_id INTEGER NOT NULL REFERENCES invoice_items(id),
  qty INTEGER NOT NULL, amount INTEGER NOT NULL, cost_back INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS purchases (
  id INTEGER PRIMARY KEY, seller_name TEXT NOT NULL DEFAULT '', seller_phone TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '', total INTEGER NOT NULL, user_id INTEGER NOT NULL REFERENCES users(id), at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS purchase_items (
  id INTEGER PRIMARY KEY, purchase_id INTEGER NOT NULL REFERENCES purchases(id), product_id INTEGER NOT NULL REFERENCES products(id),
  name TEXT NOT NULL, serials TEXT NOT NULL DEFAULT '', qty INTEGER NOT NULL, cost INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS stock_moves (
  id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id), delta INTEGER NOT NULL, kind TEXT NOT NULL,
  ref INTEGER, user_id INTEGER, note TEXT NOT NULL DEFAULT '', at TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS ix_moves ON stock_moves(product_id);
CREATE TABLE IF NOT EXISTS wallets (
  user_id INTEGER NOT NULL REFERENCES users(id), product_id INTEGER NOT NULL REFERENCES products(id),
  balance INTEGER NOT NULL DEFAULT 0 CHECK (balance >= 0), PRIMARY KEY (user_id, product_id));
CREATE TABLE IF NOT EXISTS wallet_moves (
  id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL, product_id INTEGER NOT NULL, delta INTEGER NOT NULL, kind TEXT NOT NULL,
  ref INTEGER, note TEXT NOT NULL DEFAULT '', by_id INTEGER NOT NULL, at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS stocktakes (
  id INTEGER PRIMARY KEY, department_id INTEGER NOT NULL REFERENCES departments(id), user_id INTEGER NOT NULL REFERENCES users(id),
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','applied','discarded')), started_at TEXT NOT NULL, closed_at TEXT);
CREATE TABLE IF NOT EXISTS stocktake_counts (
  stocktake_id INTEGER NOT NULL REFERENCES stocktakes(id), product_id INTEGER NOT NULL REFERENCES products(id),
  counted INTEGER NOT NULL, expected INTEGER, PRIMARY KEY (stocktake_id, product_id));
CREATE TABLE IF NOT EXISTS stocktake_serials (
  stocktake_id INTEGER NOT NULL, serial_id INTEGER NOT NULL, PRIMARY KEY (stocktake_id, serial_id));
