#!/usr/bin/env bash
set -Eeuo pipefail
script="$(cd "$(dirname "$0")" && pwd)/sqlite-backup.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/repo" "$tmp/backups"
db="$tmp/source.sqlite"
sqlite3 "$db" <<'SQL'
CREATE TABLE products(id TEXT PRIMARY KEY, stock INTEGER NOT NULL);
CREATE TABLE orders(id INTEGER PRIMARY KEY, total INTEGER NOT NULL);
INSERT INTO products VALUES ('oud', 19);
INSERT INTO orders VALUES (501, 1250);
PRAGMA journal_mode=WAL;
SQL
bash "$script" backup "$db" "$tmp/backups" 2
backup="$(find "$tmp/backups" -maxdepth 1 -name 'saja-*.sqlite' -type f | head -n 1)"
test -n "$backup"
sqlite3 "$db" "UPDATE products SET stock=0; DELETE FROM orders;"
restored="$tmp/restored/restored.sqlite"
bash "$script" restore "$backup" "$restored"
test "$(sqlite3 "$restored" "SELECT stock FROM products WHERE id='oud';")" = "19"
test "$(sqlite3 "$restored" "SELECT total FROM orders WHERE id=501;")" = "1250"
if bash "$script" restore "$backup" "$restored" >/dev/null 2>&1; then
  echo "restore unexpectedly overwrote an existing database" >&2
  exit 1
fi
test "$(sqlite3 "$restored" 'PRAGMA integrity_check;')" = "ok"

# Exercise retention pruning with three distinct timestamped snapshots and a limit of two.
sleep 1
bash "$script" backup "$db" "$tmp/backups" 2 >/dev/null
sleep 1
bash "$script" backup "$db" "$tmp/backups" 2 >/dev/null
test "$(find "$tmp/backups" -maxdepth 1 -type f -name 'saja-*.sqlite' | wc -l | tr -d ' ')" = "2"
test "$(find "$tmp/backups" -maxdepth 1 -type f -name 'saja-*.sqlite.meta' | wc -l | tr -d ' ')" = "2"
echo "SQLite backup/restore and retention test passed"
