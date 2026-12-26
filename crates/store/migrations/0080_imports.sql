-- One move from another system. A merchant has one at a time, and all its files, rows and names stay
-- with it, so a second reading updates and never doubles.
CREATE TABLE imports (
  import_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios, -- where its classes are
  source TEXT NOT NULL CHECK (source IN ('mindbody','arketa','csv','openmind')),
  future_uses TEXT NOT NULL CHECK (future_uses IN ('already_taken','not_yet')),
  state TEXT NOT NULL CHECK (state IN ('open','applied','moved','undone')),
  round INTEGER NOT NULL,                   -- how often it was read
  step_json TEXT,                           -- Step: what the job does next. NULL: it waits for a person
  fault TEXT,                               -- why the last step failed
  signed_json TEXT,                         -- SignedOff: autopay is off, and why what differs may stay
  started_by TEXT NOT NULL REFERENCES people,
  started_at INTEGER NOT NULL,
  moved_at INTEGER,
  bills_from INTEGER                        -- when a person let the first bills go out
) STRICT;
CREATE UNIQUE INDEX one_import ON imports (merchant_id) WHERE state <> 'undone';

-- A file someone brought. Its bytes are in the bucket, and are deleted 60 days after the move.
CREATE TABLE import_files (
  file_id TEXT PRIMARY KEY,
  import_id TEXT NOT NULL REFERENCES imports,
  name TEXT NOT NULL,
  bytes INTEGER NOT NULL CHECK (bytes > 0),
  part_bytes INTEGER NOT NULL CHECK (part_bytes > 0),
  parts_here INTEGER NOT NULL DEFAULT 0,    -- they come in order
  layout_json TEXT,                         -- Layout: what it is about, and its columns
  head_json TEXT,                           -- Head: the names of its columns and some values of each
  read_in INTEGER,                          -- the round it was read in. NULL: not yet
  rows_read INTEGER NOT NULL DEFAULT 0,
  added_at INTEGER NOT NULL
) STRICT;
CREATE INDEX import_files_of ON import_files (import_id, read_in);

CREATE TABLE import_rows (
  import_id TEXT NOT NULL REFERENCES imports,
  part TEXT NOT NULL,                       -- ImportPart, closed set in code
  outside_id TEXT NOT NULL,
  other_name TEXT,                          -- how rows of other files may name it, such as an email
  who TEXT,                                 -- the client it is about: their outside id, or an email
  record_json TEXT NOT NULL,                -- Record
  record_hash TEXT NOT NULL,
  troubles_json TEXT NOT NULL,              -- list of Trouble
  verdict TEXT NOT NULL CHECK (verdict IN ('unchecked','create','link','update','same','gone','left_out','over','problem')),
  sort TEXT NOT NULL,                       -- the order in which rows of one part are worked on
  round INTEGER NOT NULL,                   -- the last round it was in
  our_id TEXT,
  made INTEGER NOT NULL DEFAULT 0 CHECK (made IN (0,1)), -- 1: the import made ours, so undoing removes it
  applied_json TEXT,                        -- the record as it was last brought over
  PRIMARY KEY (import_id, part, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX import_rows_verdict ON import_rows (import_id, part, verdict, sort);
CREATE INDEX import_rows_other ON import_rows (import_id, part, other_name) WHERE other_name IS NOT NULL;
CREATE INDEX import_rows_who ON import_rows (import_id, part, who) WHERE who IS NOT NULL;
CREATE INDEX import_rows_ours ON import_rows (our_id) WHERE our_id IS NOT NULL;

-- What the names of the old system stand for. A person decides each.
CREATE TABLE import_names (
  import_id TEXT NOT NULL REFERENCES imports,
  kind TEXT NOT NULL CHECK (kind IN ('service','staff','room','pass','membership','appointment')),
  plain TEXT NOT NULL,                      -- in small letters without signs
  name TEXT NOT NULL,
  decision TEXT NOT NULL CHECK (decision IN ('open','ours','create','leave_out')),
  our_id TEXT,
  made INTEGER NOT NULL DEFAULT 0 CHECK (made IN (0,1)),
  decided_by TEXT REFERENCES people,
  PRIMARY KEY (import_id, kind, plain)
) STRICT, WITHOUT ROWID;

-- What happened before the move. Shown on the client's page and in reports; never in the journal.
CREATE TABLE past_visits (
  import_id TEXT NOT NULL REFERENCES imports,
  outside_id TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  service_name TEXT NOT NULL,
  instructor_name TEXT,
  on_day TEXT NOT NULL,
  outcome TEXT NOT NULL CHECK (outcome IN ('attended','no_show','late_cancelled','cancelled','unknown')),
  PRIMARY KEY (import_id, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX past_visits_person ON past_visits (person_id, on_day);

CREATE TABLE past_sales (
  import_id TEXT NOT NULL REFERENCES imports,
  outside_id TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  on_day TEXT NOT NULL,
  description TEXT NOT NULL,
  paid_with TEXT,
  total_cents INTEGER NOT NULL,
  PRIMARY KEY (import_id, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX past_sales_person ON past_sales (person_id, on_day);
