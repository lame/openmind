-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What was agreed with someone who works in a studio. It is never changed: other terms begin on a day.
CREATE TABLE pay_agreements (
  agreement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  service_id TEXT REFERENCES services,      -- NULL: every service
  terms_json TEXT NOT NULL,                 -- PayTerms, a tagged union
  from_on TEXT NOT NULL,
  until_on TEXT,                            -- the last day; the day before from_on: it was taken back
  agreed_by TEXT NOT NULL REFERENCES people,
  agreed_at INTEGER NOT NULL
) STRICT;
CREATE INDEX pay_agreements_person ON pay_agreements (studio_id, person_id);

-- What a person added to what someone is owed, or took off.
CREATE TABLE pay_extras (
  pay_extra_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  on_day TEXT NOT NULL,
  label TEXT NOT NULL CHECK (label <> ''),
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0),
  added_by TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  removed_by TEXT REFERENCES people,
  removed_at INTEGER,
  CHECK ((removed_at IS NULL) = (removed_by IS NULL))
) STRICT;
CREATE INDEX pay_extras_day ON pay_extras (studio_id, on_day) WHERE removed_at IS NULL;

-- A statement that waits, because a person said so. A row that is gone was let go.
CREATE TABLE pay_holds (
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  from_on TEXT NOT NULL,                    -- the first day of the pay period
  because TEXT NOT NULL CHECK (because <> ''),
  held_by TEXT NOT NULL REFERENCES people,
  held_at INTEGER NOT NULL,
  PRIMARY KEY (studio_id, person_id, from_on)
) STRICT, WITHOUT ROWID;

-- What someone is paid for a pay period, as it was released. Until then it is worked out each time,
-- and nothing of it is kept.
CREATE TABLE pay_statements (
  statement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  from_on TEXT NOT NULL,
  until_on TEXT NOT NULL,
  total_cents INTEGER NOT NULL,             -- the sum of its lines
  carried_cents INTEGER NOT NULL CHECK (carried_cents <= 0), -- paid too much before, and still open
  to_pay_cents INTEGER NOT NULL CHECK (to_pay_cents = max(0, total_cents + carried_cents)),
  released_by TEXT NOT NULL REFERENCES people,
  released_at INTEGER NOT NULL,
  paid_on TEXT,
  paid_how TEXT CHECK (paid_how IN ('bank','cash','check','payroll')),
  paid_by TEXT REFERENCES people,           -- who said so
  CHECK (from_on <= until_on),
  CHECK ((paid_on IS NULL) = (paid_how IS NULL) AND (paid_on IS NULL) = (paid_by IS NULL)),
  UNIQUE (studio_id, person_id, from_on, until_on)
) STRICT;
CREATE INDEX pay_statements_person ON pay_statements (person_id, until_on);

CREATE TABLE pay_lines (
  statement_id TEXT NOT NULL REFERENCES pay_statements,
  line INTEGER NOT NULL,
  about_kind TEXT NOT NULL CHECK (about_kind IN ('session','hours','salary','extra')),
  about_id TEXT NOT NULL,                   -- a session, the Monday of a week, or an extra
  label TEXT NOT NULL,
  day TEXT NOT NULL,
  basis_json TEXT NOT NULL,                 -- PayBasis: every number that it was worked out from
  worth_cents INTEGER NOT NULL,
  paid_before_cents INTEGER NOT NULL,       -- by earlier statements, for the same thing
  amount_cents INTEGER NOT NULL CHECK (amount_cents = worth_cents - paid_before_cents),
  PRIMARY KEY (statement_id, line),
  UNIQUE (statement_id, about_kind, about_id)
) STRICT, WITHOUT ROWID;
