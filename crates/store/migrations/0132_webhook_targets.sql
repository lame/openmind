-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Servers of the studio's own that are told what happens.
CREATE TABLE webhook_targets (
  webhook_target_id TEXT PRIMARY KEY,
  url TEXT NOT NULL,
  kinds_json TEXT NOT NULL,                 -- list of public event kinds
  secret_number INTEGER NOT NULL,           -- the secrets are made from the root key and this
  old_secret_until INTEGER,                 -- until then the one before signs too
  sent_seq INTEGER NOT NULL,                -- of events: all up to this one are settled
  resumed INTEGER NOT NULL,
  created_by TEXT NOT NULL REFERENCES people,
  last_ok_at INTEGER,
  failing_since INTEGER,
  paused_at INTEGER                         -- after a day of failing
) STRICT;
