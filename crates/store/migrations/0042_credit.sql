-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A gift card is turned into the credit of a client once, as a whole.
CREATE TABLE gift_cards (
  gift_card_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  order_line_id TEXT REFERENCES order_lines,  -- NULL for one that was imported
  code_hash TEXT NOT NULL UNIQUE,             -- to find it
  code_sealed TEXT NOT NULL,                  -- to show it to the buyer and to staff again
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  last_day TEXT,
  state TEXT NOT NULL CHECK (state IN ('active','used','void','expired')),
  used_by_person_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  closed_at INTEGER
) STRICT;
CREATE INDEX gift_cards_line ON gift_cards (order_line_id);
CREATE INDEX gift_cards_last_day ON gift_cards (merchant_id, last_day) WHERE state = 'active';

-- What a merchant owes a client, to spend there. Append-only; the credit is the sum.
CREATE TABLE credit_moves (
  move_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  person_id TEXT NOT NULL REFERENCES people,
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0),
  reason TEXT NOT NULL CHECK (reason IN ('spent','refund','given','gift_card','import')),
  payment_id TEXT REFERENCES payments,        -- of what it was spent on, or came back from
  note TEXT,
  by_person_id TEXT REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX credit_moves_person ON credit_moves (person_id, merchant_id);
CREATE TRIGGER credit_not_below_zero BEFORE INSERT ON credit_moves
WHEN NEW.amount_cents + (SELECT coalesce(sum(amount_cents), 0) FROM credit_moves
                         WHERE person_id = NEW.person_id AND merchant_id = NEW.merchant_id) < 0
BEGIN SELECT raise(ABORT, 'more than the credit'); END;
