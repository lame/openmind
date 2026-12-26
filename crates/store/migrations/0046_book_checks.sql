-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What the last check of the books of a merchant found. Each night they are counted a second time,
-- from orders, passes, billing periods, gift cards and credit.
CREATE TABLE book_checks (
  merchant_id TEXT PRIMARY KEY REFERENCES merchants,
  at INTEGER NOT NULL,
  off_json TEXT NOT NULL                    -- Vec<Mismatch>, [] when all is well
) STRICT;
