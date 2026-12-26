-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A code that a client says or types to pay less.
CREATE TABLE discounts (
  discount_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  code TEXT NOT NULL COLLATE NOCASE,
  kind TEXT NOT NULL CHECK (kind IN ('percent','amount')),
  value INTEGER NOT NULL CHECK (value > 0), -- bps or cents
  from_at INTEGER NOT NULL,
  until_at INTEGER,
  max_uses INTEGER CHECK (max_uses > 0),
  per_person INTEGER CHECK (per_person > 0),
  version INTEGER NOT NULL,
  UNIQUE (merchant_id, code)
) STRICT;

-- Orders that a code made cheaper. One that nobody paid is void, and does not count.
CREATE TABLE discount_uses (
  discount_id TEXT NOT NULL REFERENCES discounts,
  order_id TEXT NOT NULL REFERENCES orders,
  person_id TEXT REFERENCES people,
  amount_cents INTEGER NOT NULL,
  PRIMARY KEY (discount_id, order_id)
) STRICT, WITHOUT ROWID;
