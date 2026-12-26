-- What a marketing plan brought in: docs/design/14-marketing-hub.md.

-- The plan whose link brought someone, as their own browser said after they signed in. Nobody who
-- did not sign in is stored. A booking counts for the last arrival before it.
CREATE TABLE plan_arrivals (
  person_id TEXT NOT NULL REFERENCES people,
  arrived_at INTEGER NOT NULL,
  plan_id TEXT NOT NULL REFERENCES marketing_plans,
  source TEXT NOT NULL,
  medium TEXT NOT NULL,
  is_new INTEGER NOT NULL CHECK (is_new IN (0,1)), -- it led to a new account
  PRIMARY KEY (person_id, arrived_at)
) STRICT, WITHOUT ROWID;
CREATE INDEX plan_arrivals_plan ON plan_arrivals (plan_id);
CREATE INDEX plan_arrivals_age ON plan_arrivals (arrived_at);
CREATE INDEX bookings_by ON bookings (booked_by, created_at) WHERE booked_by IS NOT NULL;
