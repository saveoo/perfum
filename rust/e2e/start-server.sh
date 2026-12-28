#!/usr/bin/env bash
set -Eeuo pipefail
E2E_DIR="$(cd "$(dirname "$0")" && pwd)"
RUST_DIR="$(cd "$E2E_DIR/.." && pwd)"
ROOT="$(cd "$RUST_DIR/.." && pwd)"
BIN="$RUST_DIR/target/release/saja-server"
TMP="$(mktemp -d)"
DB="${SAJA_E2E_DB_PATH:-$TMP/e2e.sqlite}"
STATIC_DIR="$TMP/static"
if [[ -n "${SAJA_E2E_DB_PATH:-}" ]]; then
  mkdir -p "$(dirname "$DB")"
  [[ ! -e "$DB" ]] || { echo "Refusing to overwrite existing E2E fixture database: $DB" >&2; exit 1; }
fi
PID=""

cleanup() {
  if [[ -n "$PID" ]]; then
    kill "$PID" 2>/dev/null || true
    wait "$PID" 2>/dev/null || true
  fi
  rm -rf "$TMP"
}
trap cleanup EXIT INT TERM

command -v sqlite3 >/dev/null || { echo "sqlite3 is required for the E2E fixture" >&2; exit 1; }
[[ -x "$BIN" ]] || { echo "Rust release binary not found: $BIN" >&2; exit 1; }

sqlite3 "$DB" <<'SQL'
PRAGMA journal_mode=WAL;
CREATE TABLE products (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL, family TEXT NOT NULL,
  badge TEXT NOT NULL DEFAULT '', image TEXT NOT NULL, short_notes TEXT NOT NULL DEFAULT '',
  description TEXT NOT NULL DEFAULT '', story TEXT NOT NULL DEFAULT '',
  top_notes TEXT NOT NULL DEFAULT '', heart_notes TEXT NOT NULL DEFAULT '',
  base_notes TEXT NOT NULL DEFAULT '', longevity INTEGER NOT NULL DEFAULT 80,
  sillage INTEGER NOT NULL DEFAULT 70, price_50 INTEGER NOT NULL,
  price_100 INTEGER NOT NULL, stock INTEGER NOT NULL, featured INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL, archived INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE orders (
  id INTEGER PRIMARY KEY AUTOINCREMENT, customer_name TEXT NOT NULL, phone TEXT NOT NULL,
  governorate TEXT NOT NULL, address TEXT NOT NULL, notes TEXT NOT NULL DEFAULT '',
  items_json TEXT NOT NULL, subtotal INTEGER NOT NULL, discount_amount INTEGER NOT NULL DEFAULT 0,
  shipping_fee INTEGER NOT NULL, total INTEGER NOT NULL, status TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE coupons (
  code TEXT PRIMARY KEY, percent INTEGER NOT NULL, active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL, expires_at TEXT NOT NULL DEFAULT '', usage_limit INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO products
(id,name,category,family,badge,image,short_notes,description,top_notes,heart_notes,base_notes,
 longevity,sillage,price_50,price_100,stock,featured,created_at,archived)
VALUES
('test-oud','عود الاختبار','oud','عود وشرقي','اختبار','images/hero-oud.jpg',
 'زعفران وعنبر','عطر اختبار اصطناعي','زعفران','ورد','عنبر',
 80,70,780,1290,50,1,'2026-12-27T00:00:00Z',0);
INSERT INTO coupons(code,percent,active,created_at,expires_at,usage_limit)
VALUES('TEST10',10,1,'2026-12-27T00:00:00Z','',10);
CREATE TABLE messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, phone TEXT NOT NULL DEFAULT '',
  email TEXT NOT NULL DEFAULT '', message TEXT NOT NULL, created_at TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'new', replied_at TEXT NOT NULL DEFAULT ''
);
CREATE TABLE newsletter (
  id INTEGER PRIMARY KEY AUTOINCREMENT, email TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL
);
CREATE TABLE reviews (
  id INTEGER PRIMARY KEY AUTOINCREMENT, product_id TEXT NOT NULL, author TEXT NOT NULL,
  rating INTEGER NOT NULL, comment TEXT NOT NULL, created_at TEXT NOT NULL,
  user_id INTEGER, order_id INTEGER
);
INSERT INTO messages(name,phone,email,message,created_at,status,replied_at)
VALUES('رسالة إدارة اصطناعية','01000000000','message-e2e@example.test',
       'SYNTHETIC-E2E-MESSAGE','2026-12-27T00:00:00Z','new','');
INSERT INTO newsletter(email,created_at)
VALUES('newsletter-e2e@example.test','2026-12-27T00:00:00Z');
INSERT INTO reviews(product_id,author,rating,comment,created_at)
VALUES('test-oud','مراجع اختبار',5,'SYNTHETIC-E2E-REVIEW','2026-12-27T00:00:00Z');
INSERT INTO settings(key,value) VALUES ('shipping_fee','60'),('free_shipping_threshold','800');
SQL

if [[ "${SAJA_E2E_FIXTURE_ONLY:-0}" == "1" ]]; then
  echo "Synthetic Rust E2E database created at $DB"
  exit 0
fi

export HOST=127.0.0.1
export PORT=18765
export SAJA_DB_PATH="$DB"
mkdir -p "$STATIC_DIR"
find "$ROOT/saja-perfumes" -maxdepth 1 -type f \
  \( -name '*.html' -o -name '*.js' -o -name '*.css' -o -name 'robots.txt' \) \
  -exec cp {} "$STATIC_DIR/" \;
cp -a "$ROOT/saja-perfumes/images" "$STATIC_DIR/images"
export SAJA_STATIC_DIR="$STATIC_DIR"
export ADMIN_PASSWORD="synthetic-admin-password"
export RUST_LOG="saja_perfumes=info,tower_http=warn"

"$BIN" &
PID=$!
for _ in $(seq 1 60); do
  if curl --fail --silent http://127.0.0.1:18765/api/ready >/dev/null; then
    wait "$PID"
    exit $?
  fi
  if ! kill -0 "$PID" 2>/dev/null; then
    wait "$PID"
    exit $?
  fi
  sleep 1
done
echo "Rust E2E server did not become ready" >&2
exit 1
