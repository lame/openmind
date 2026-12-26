-- Metrics, and tests that compare the variations of a flag by them: docs/design/21-flags.md.

CREATE TABLE metrics (
  metric_key TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  measure_json TEXT NOT NULL,               -- Measure: what it counts never changes
  is_archived INTEGER NOT NULL CHECK (is_archived IN (0,1)),
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE flag_tests (
  flag_test_id TEXT PRIMARY KEY,
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  rule_id TEXT,                             -- empty for everyone whom no rule fits
  plan_json TEXT NOT NULL,                  -- FlagTestPlan
  state TEXT NOT NULL CHECK (state IN ('draft','running','ended','cancelled')),
  by_person INTEGER NOT NULL CHECK (by_person IN (0,1)), -- each person counts once, not each browser
  compared_json TEXT NOT NULL,              -- the variations and shares at the start
  why_ended TEXT CHECK (why_ended IN ('stopped','got_worse','shares_wrong','flag_changed','finished','too_few')),
  worse_metric TEXT REFERENCES metrics,
  created_at INTEGER NOT NULL,
  started_at INTEGER,
  ended_at INTEGER,
  found_json TEXT,                          -- what it found, kept when it ends
  version INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX flag_tests_running ON flag_tests (flag_key, environment, coalesce(rule_id, ''))
  WHERE state = 'running';

-- One visitor in one test, known only by keyed hashes. Deleted 30 days after the end.
CREATE TABLE flag_test_units (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  person_hash TEXT,                         -- once they signed in, so that an order counts
  variation TEXT NOT NULL,
  seen_at INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, unit_hash)
) STRICT, WITHOUT ROWID;
CREATE INDEX flag_test_units_of ON flag_test_units (flag_test_id, person_hash)
  WHERE person_hash IS NOT NULL;

-- How many saw each variation, so that nobody has to count them every few minutes.
CREATE TABLE flag_test_seen (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  variation TEXT NOT NULL,
  visitors INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, variation)
) STRICT, WITHOUT ROWID;

-- What pages said already, so that a request that comes twice counts once.
CREATE TABLE flag_test_events (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  event_hash TEXT NOT NULL,
  PRIMARY KEY (flag_test_id, event_hash)
) STRICT, WITHOUT ROWID;

-- What a visitor did, for each metric.
CREATE TABLE flag_test_values (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  metric_key TEXT NOT NULL REFERENCES metrics,
  times INTEGER NOT NULL,
  total INTEGER NOT NULL,
  value INTEGER NOT NULL,                   -- the one number that counts
  PRIMARY KEY (flag_test_id, unit_hash, metric_key)
) STRICT, WITHOUT ROWID;

-- How many with this variation have this number, and had that one in as long a time before.
CREATE TABLE flag_test_sums (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  metric_key TEXT NOT NULL REFERENCES metrics,
  variation TEXT NOT NULL,
  before INTEGER NOT NULL,                  -- 0 where it is not known or not asked for
  value INTEGER NOT NULL,
  visitors INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, metric_key, variation, before, value)
) STRICT, WITHOUT ROWID;

-- What someone did before they saw the test, for each metric that makes up for it.
CREATE TABLE flag_test_before (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  metric_key TEXT NOT NULL REFERENCES metrics,
  value INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, unit_hash, metric_key)
) STRICT, WITHOUT ROWID;

-- What the plan of a test asks to know of its visitors, such as their country.
CREATE TABLE flag_test_traits (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  trait TEXT NOT NULL,                      -- the kind and the attribute, such as visitor.country
  value TEXT NOT NULL,
  PRIMARY KEY (flag_test_id, unit_hash, trait)
) STRICT, WITHOUT ROWID;

-- To find the largest groups.
CREATE INDEX flag_test_traits_by ON flag_test_traits (flag_test_id, trait, value);

-- How often pages showed each variation on each day, as they say.
CREATE TABLE flag_days (
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  on_day TEXT NOT NULL,
  variation TEXT NOT NULL,
  times INTEGER NOT NULL,
  PRIMARY KEY (flag_key, environment, on_day, variation)
) STRICT, WITHOUT ROWID;
CREATE INDEX flag_days_old ON flag_days (on_day);
