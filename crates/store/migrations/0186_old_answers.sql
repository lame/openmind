-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What the website's server said that the old system answered, next to what we would have said.
CREATE TABLE old_answers (
  import_id TEXT NOT NULL REFERENCES imports,
  about TEXT NOT NULL CHECK (about IN ('places','client')),
  outside_id TEXT NOT NULL,                 -- the class or client as the old system calls it
  service_id TEXT,                          -- what the class was, kept because a class that is over goes here too. NULL for a client
  starts_at INTEGER,                        -- when the class starts. NULL for a client
  at INTEGER NOT NULL,                      -- when the old system answered
  theirs_json TEXT NOT NULL,                -- SaidSide
  ours_json TEXT NOT NULL,                  -- SaidSide
  differs INTEGER NOT NULL CHECK (differs IN (0,1)),
  differs_since INTEGER,                    -- since when it differs without a break
  PRIMARY KEY (import_id, about, outside_id),
  CHECK ((differs = 1) = (differs_since IS NOT NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX old_answers_differs ON old_answers (import_id, differs_since)
  WHERE differs = 1;

-- The key with which the website's server sends answers. Only its hash is kept.
CREATE TABLE old_answer_keys (
  import_id TEXT PRIMARY KEY REFERENCES imports,
  key_hash TEXT NOT NULL,
  made_at INTEGER NOT NULL,
  made_by TEXT NOT NULL REFERENCES people,
  last_at INTEGER,                          -- when the last answer came
  skipped INTEGER NOT NULL DEFAULT 0,
  unknown INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;
