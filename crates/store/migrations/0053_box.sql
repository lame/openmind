CREATE TABLE box_orders (
  order_id TEXT PRIMARY KEY REFERENCES orders,
  credit_cents INTEGER NOT NULL CHECK (credit_cents >= 0),
  left_at INTEGER                           -- the person gave it up. No other card is tried
) STRICT, WITHOUT ROWID;

CREATE TABLE box_payments (
  payment_id TEXT PRIMARY KEY REFERENCES payments,
  confirmation_token TEXT,                  -- Stripe's name for what was typed. Useless without our key
  payment_method_id TEXT REFERENCES payment_methods, -- or a saved card
  keeps_card INTEGER NOT NULL CHECK (keeps_card IN (0,1)),
  network_hash TEXT,                        -- of the box's call. NULL after a day
  CHECK ((confirmation_token IS NULL) <> (payment_method_id IS NULL))
) STRICT, WITHOUT ROWID;

-- Declined cards in the box, to be counted for a person and a network. Deleted after a day.
CREATE TABLE card_declines (
  payment_id TEXT NOT NULL REFERENCES payments,
  at INTEGER NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  network_hash TEXT NOT NULL,
  PRIMARY KEY (payment_id, at)
) STRICT, WITHOUT ROWID;
CREATE INDEX card_declines_person ON card_declines (person_id, at);
CREATE INDEX card_declines_network ON card_declines (network_hash, at);
