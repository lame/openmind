-- What is known of the visitors of a test, and how often pages show a flag: docs/design/21-flags.md.

-- Made anew with what they did before. Nothing was counted with the one before it.
DROP TABLE flag_test_sums;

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
