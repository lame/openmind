-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Credit has one reason more. SQLite cannot change a check, so the rows move to a new table, in
-- their order.
DROP TRIGGER credit_not_below_zero;
DROP INDEX credit_moves_person;
ALTER TABLE credit_moves RENAME TO credit_moves_before;
CREATE TABLE credit_moves (
  move_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  person_id TEXT NOT NULL REFERENCES people,
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0),
  reason TEXT NOT NULL CHECK (reason IN ('spent','refund','given','gift_card','import','referral')),
  payment_id TEXT REFERENCES payments,        -- of what it was spent on, or came back from
  note TEXT,
  by_person_id TEXT REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
INSERT INTO credit_moves SELECT * FROM credit_moves_before ORDER BY rowid;
DROP TABLE credit_moves_before;
CREATE INDEX credit_moves_person ON credit_moves (person_id, merchant_id);
CREATE TRIGGER credit_not_below_zero BEFORE INSERT ON credit_moves
WHEN NEW.amount_cents + (SELECT coalesce(sum(amount_cents), 0) FROM credit_moves
                         WHERE person_id = NEW.person_id AND merchant_id = NEW.merchant_id) < 0
BEGIN SELECT raise(ABORT, 'more than the credit'); END;

-- What a client gets for bringing a friend, and what the friend gets off the first sale.
CREATE TABLE referral_offers (
  merchant_id TEXT PRIMARY KEY REFERENCES merchants,
  is_on INTEGER NOT NULL CHECK (is_on IN (0,1)),
  kind TEXT NOT NULL CHECK (kind IN ('percent','amount')),
  value INTEGER NOT NULL CHECK (value > 0), -- bps or cents
  reward_cents INTEGER NOT NULL CHECK (reward_cents > 0),
  version INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- The code that a client passes on. It is the same at every merchant.
CREATE TABLE referral_codes (
  code TEXT PRIMARY KEY COLLATE NOCASE,
  person_id TEXT NOT NULL UNIQUE REFERENCES people
) STRICT, WITHOUT ROWID;

-- Sales to friends. The reward is what was promised when the friend bought.
CREATE TABLE referrals (
  order_id TEXT PRIMARY KEY REFERENCES orders,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  referrer_id TEXT NOT NULL REFERENCES people,
  friend_id TEXT NOT NULL REFERENCES people,
  reward_cents INTEGER NOT NULL CHECK (reward_cents > 0),
  state TEXT NOT NULL CHECK (state IN ('waiting','rewarded','refused')),
  move_id TEXT REFERENCES credit_moves,
  created_at INTEGER NOT NULL,
  CHECK ((state = 'rewarded') = (move_id IS NOT NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX referrals_friend ON referrals (friend_id);
CREATE INDEX referrals_referrer ON referrals (referrer_id);
CREATE INDEX referrals_waiting ON referrals (created_at) WHERE state = 'waiting';
