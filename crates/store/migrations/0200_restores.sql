-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- When an old backup came back while there was a newer one. What was newer than it was forgotten then, also
-- that it was paid back. So a backup from in between waits until the newest one of then has come back, and
-- then the row goes.
CREATE TABLE restores (
  at INTEGER PRIMARY KEY,
  backup_id TEXT NOT NULL,                  -- the one that came back
  newest_id TEXT NOT NULL                   -- the newest one then, which is perhaps gone by now
) STRICT;
