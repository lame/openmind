-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Every line of the balance that Stripe keeps for a merchant, once. What of it the books have is in
-- `books_cents`, and the rest is of sales that were not made here.
CREATE TABLE balance_lines (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_ref TEXT NOT NULL,
  at INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('payment','refund','unused','paid_back_there','dispute','provider_fee','payout','elsewhere','unknown')),
  provider_word TEXT,                       -- of an unknown kind, SafeCode
  currency TEXT NOT NULL,                   -- a line in another one than the merchant's has no shares
  amount_cents INTEGER NOT NULL,            -- before the fees; what left the balance is below zero
  processing_fee_cents INTEGER NOT NULL,
  platform_fee_cents INTEGER NOT NULL,      -- Openmind Cloud's share
  books_cents INTEGER NOT NULL,             -- after the fees
  elsewhere_cents INTEGER NOT NULL,
  payment_id TEXT REFERENCES payments,
  payout_id TEXT REFERENCES payouts,
  PRIMARY KEY (merchant_id, provider_ref)
) STRICT, WITHOUT ROWID;
CREATE INDEX balance_lines_look ON balance_lines (merchant_id, at)
  WHERE kind IN ('paid_back_there','dispute','unknown');
CREATE INDEX balance_lines_payout ON balance_lines (payout_id) WHERE payout_id IS NOT NULL;

-- How far the balance of an account has been read, and what was in it then.
CREATE TABLE balance_reads (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  read_from INTEGER NOT NULL,               -- what came before is not looked at
  read_until INTEGER NOT NULL,
  books_cents INTEGER NOT NULL,
  elsewhere_cents INTEGER NOT NULL
) STRICT;

CREATE INDEX payouts_day ON payouts (merchant_id, arrives_on);
CREATE INDEX cash_counts_studio ON cash_counts (studio_id, at);

-- What was taken out of the drawer after it was counted, and brought to the bank.
CREATE TABLE cash_banked (
  cash_count_id TEXT PRIMARY KEY REFERENCES cash_counts,
  banked_cents INTEGER NOT NULL CHECK (banked_cents > 0)
) STRICT;

-- An account that was connected before is read from its first day.
INSERT INTO balance_reads (connection_id, read_from, read_until, books_cents, elsewhere_cents)
SELECT connection_id, created_at, created_at, 0, 0 FROM connections WHERE service = 'stripe';
