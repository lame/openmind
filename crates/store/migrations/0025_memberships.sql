-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE TABLE payment_methods (
  payment_method_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_ref TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('card','bank')),
  brand TEXT NOT NULL,
  last4 TEXT NOT NULL,
  expires TEXT,                             -- YYYY-MM
  is_default INTEGER NOT NULL CHECK (is_default IN (0,1)),
  state TEXT NOT NULL CHECK (state IN ('usable','expired','removed')),
  UNIQUE (merchant_id, provider_ref)
) STRICT;

CREATE TABLE memberships (
  membership_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  payer_id TEXT NOT NULL REFERENCES people,
  product_id TEXT NOT NULL REFERENCES products,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios, -- where they joined; its income
  state TEXT NOT NULL CHECK (state IN ('pending','active','frozen','past_due','ending','ended')),
  terms_json TEXT NOT NULL,                 -- Agreement: the terms and the price of that day
  payment_method_id TEXT REFERENCES payment_methods,
  anchor_day INTEGER NOT NULL CHECK (anchor_day BETWEEN 1 AND 31),
  started_on TEXT NOT NULL,
  next_bill_on TEXT NOT NULL,               -- the first day that no period covers
  committed_until_on TEXT,
  not_before_on TEXT,                       -- imported: never billed for a period that starts before this day
  end_on TEXT,
  billing_hold TEXT CHECK (billing_hold IN ('no_payment_method','staff')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX memberships_person ON memberships (person_id);
CREATE INDEX memberships_payer ON memberships (payer_id);
CREATE INDEX memberships_product ON memberships (product_id, person_id);
CREATE INDEX memberships_due ON memberships (merchant_id, next_bill_on) WHERE state IN ('active','ending');
CREATE INDEX memberships_end ON memberships (merchant_id, end_on) WHERE state = 'ending';

-- The days a member takes a break. A freeze can be planned, and ends early when until_on is set back.
CREATE TABLE membership_freezes (
  membership_id TEXT NOT NULL REFERENCES memberships,
  from_on TEXT NOT NULL,
  until_on TEXT NOT NULL,                   -- exclusive
  state TEXT NOT NULL CHECK (state IN ('planned','running','over')),
  PRIMARY KEY (membership_id, from_on),
  CHECK (from_on < until_on)
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX one_freeze ON membership_freezes (membership_id) WHERE state <> 'over';
CREATE INDEX freezes_begin ON membership_freezes (from_on) WHERE state = 'planned';
CREATE INDEX freezes_end ON membership_freezes (until_on) WHERE state = 'running';

-- One row per membership per period. The unique key is what makes double billing impossible.
CREATE TABLE billing_periods (
  membership_id TEXT NOT NULL REFERENCES memberships,
  period_from_on TEXT NOT NULL,
  period_until_on TEXT NOT NULL,            -- exclusive
  number INTEGER NOT NULL,                  -- its passes are found by it; days made up after a freeze are 0
  amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0), -- without tax; earned day by day
  earned_cents INTEGER NOT NULL DEFAULT 0 CHECK (earned_cents >= 0),
  earned_until_on TEXT,                     -- the days before this one are in the books
  order_line_id TEXT UNIQUE REFERENCES order_lines, -- one sale can begin several memberships
  state TEXT NOT NULL CHECK (state IN ('due','paid','retrying','waived','uncollected')),
  attempt INTEGER NOT NULL DEFAULT 0,
  next_try_at INTEGER,                      -- when it is tried again, or when waiting for the money ends
  PRIMARY KEY (membership_id, period_from_on),
  CHECK (period_from_on < period_until_on)
) STRICT, WITHOUT ROWID;
CREATE INDEX billing_retry ON billing_periods (next_try_at) WHERE state IN ('due','retrying');
CREATE INDEX billing_unearned ON billing_periods (earned_until_on) WHERE earned_cents < amount_cents;

CREATE TRIGGER billing_no_overlap BEFORE INSERT ON billing_periods
WHEN EXISTS (SELECT 1 FROM billing_periods b WHERE b.membership_id = NEW.membership_id
             AND b.period_from_on < NEW.period_until_on AND NEW.period_from_on < b.period_until_on)
BEGIN SELECT raise(ABORT, 'billing periods overlap'); END;
CREATE TRIGGER billing_days_fixed BEFORE UPDATE ON billing_periods
WHEN OLD.membership_id IS NOT NEW.membership_id OR OLD.period_from_on IS NOT NEW.period_from_on OR OLD.period_until_on IS NOT NEW.period_until_on
BEGIN SELECT raise(ABORT, 'the days of a billing period never change'); END;

CREATE INDEX orders_owed ON orders (studio_id, created_at) WHERE state = 'awaiting_payment';
