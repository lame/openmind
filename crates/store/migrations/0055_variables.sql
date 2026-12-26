-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The variables and secrets that were set in the app. What is missing here is what the deployment
-- was given at Cloudflare.
CREATE TABLE variables (
  name TEXT NOT NULL,                       -- Variable, such as RESEND_KEY
  place TEXT NOT NULL,                      -- live, test, or test/<name of one test deployment>
  value_sealed TEXT NOT NULL,               -- all of them, so that nobody has to know which are secret
  changed_by TEXT NOT NULL REFERENCES people,
  changed_at INTEGER NOT NULL,
  PRIMARY KEY (name, place)
) STRICT;

CREATE TABLE test_deployments (
  name TEXT PRIMARY KEY,
  seen_at INTEGER                           -- when it last asked for its values; NULL: never yet
) STRICT;

-- With it a test deployment asks the live one for its values.
CREATE TABLE test_key (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  key_hash TEXT NOT NULL,
  made_at INTEGER NOT NULL
) STRICT;
