-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What a client said yes to beside the button: their saved card is charged at most this by itself.
CREATE TABLE fee_agreements (
  booking_id TEXT PRIMARY KEY REFERENCES bookings,
  person_id TEXT NOT NULL REFERENCES people,  -- who said yes. Only their own card is charged
  late_cancel_cents INTEGER CHECK (late_cancel_cents > 0),
  no_show_cents INTEGER CHECK (no_show_cents > 0),
  agreed_at INTEGER NOT NULL
) STRICT;

-- Fees that wait until the visit is settled. Until then staff can let them pass. Then an order takes
-- the place of the row.
CREATE TABLE fees_due (
  booking_id TEXT PRIMARY KEY REFERENCES bookings,
  reason TEXT NOT NULL CHECK (reason IN ('late_cancel','no_show')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0), -- before tax that is added
  due_at INTEGER NOT NULL
) STRICT;
CREATE INDEX fees_due_at ON fees_due (due_at);

-- What a fee is on a bill. Made with the first one, so that the studio can set its tax and its name.
CREATE TABLE fee_products (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  reason TEXT NOT NULL CHECK (reason IN ('late_cancel','no_show')),
  product_id TEXT NOT NULL REFERENCES products,
  PRIMARY KEY (merchant_id, reason)
) STRICT, WITHOUT ROWID;
