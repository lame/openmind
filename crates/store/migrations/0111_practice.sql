-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Practice: what the old system did, and what our rules would have done with the same.
CREATE TABLE practice (
  import_id TEXT NOT NULL REFERENCES imports,
  question TEXT NOT NULL CHECK (question IN ('booking','cancel','bill')),
  part TEXT NOT NULL,                       -- ImportPart, closed set in code
  outside_id TEXT NOT NULL,                 -- of import_rows. A bill has its day behind it
  line TEXT NOT NULL CHECK (line IN ('workshops','private_sessions','classes')),
  person_id TEXT NOT NULL REFERENCES people,
  service_id TEXT REFERENCES services,
  starts_at INTEGER,
  at INTEGER NOT NULL,                      -- when it was done there
  theirs_json TEXT,                         -- PracticeAnswer. NULL: not looked at yet
  ours_json TEXT,
  differs INTEGER NOT NULL DEFAULT 0 CHECK (differs IN (0,1)),
  note TEXT,                                -- why the difference is fine
  noted_by TEXT REFERENCES people,
  noted_at INTEGER,
  PRIMARY KEY (import_id, question, part, outside_id),
  CHECK ((theirs_json IS NULL) = (ours_json IS NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX practice_open ON practice (import_id, at, outside_id) WHERE ours_json IS NULL;
CREATE INDEX practice_differs ON practice (import_id, at, outside_id) WHERE differs = 1;
CREATE INDEX practice_cancels ON practice (service_id, starts_at) WHERE question = 'cancel';

-- When bookings were read. One that was made before the reading before the last says nothing new.
CREATE TABLE practice_readings (
  import_id TEXT NOT NULL REFERENCES imports,
  part TEXT NOT NULL,                       -- ImportPart
  round INTEGER NOT NULL,
  last_at INTEGER NOT NULL,                 -- when its file came
  before_at INTEGER,                        -- the same of the reading before
  PRIMARY KEY (import_id, part)
) STRICT, WITHOUT ROWID;
