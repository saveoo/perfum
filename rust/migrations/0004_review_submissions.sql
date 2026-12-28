-- Preserve every legacy review while reserving one active review per customer/product.
-- Existing duplicate historical reviews remain untouched; the earliest review owns the reservation.
CREATE TABLE IF NOT EXISTS review_submissions (
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    product_id TEXT NOT NULL,
    review_id INTEGER NOT NULL UNIQUE REFERENCES reviews(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    PRIMARY KEY (user_id, product_id)
);

INSERT OR IGNORE INTO review_submissions(user_id, product_id, review_id, created_at)
SELECT r.user_id, r.product_id, r.id, r.created_at
FROM reviews r
WHERE r.user_id IS NOT NULL
  AND r.id = (
      SELECT MIN(existing.id)
      FROM reviews existing
      WHERE existing.user_id = r.user_id
        AND existing.product_id = r.product_id
  );
