-- Additive idempotency ledger for safe checkout retries.
-- Apply manually to a verified database backup before deploying this Rust checkout version.
CREATE TABLE IF NOT EXISTS order_idempotency (
    idempotency_key TEXT PRIMARY KEY,
    request_hash TEXT NOT NULL,
    response_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_order_idempotency_created_at
    ON order_idempotency(created_at);
