-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The card readers that stand on the counters. They are set up at Stripe first.
CREATE TABLE card_readers (
  reader_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants, -- whose account at Stripe it belongs to
  studio_id TEXT NOT NULL REFERENCES studios,     -- where it stands
  provider_ref TEXT NOT NULL,
  name TEXT NOT NULL,                             -- as at Stripe when it was placed here
  placed_at INTEGER NOT NULL,
  removed_at INTEGER
) STRICT;
CREATE UNIQUE INDEX one_reader ON card_readers (merchant_id, provider_ref) WHERE removed_at IS NULL;

-- The payments that ask for a card on a reader.
CREATE TABLE reader_payments (
  payment_id TEXT PRIMARY KEY REFERENCES payments,
  reader_id TEXT NOT NULL REFERENCES card_readers
) STRICT, WITHOUT ROWID;
CREATE INDEX reader_payments_reader ON reader_payments (reader_id);
