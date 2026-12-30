-- The managed service's own database. It never holds a studio's clients, bookings or money: only who our
-- customers are and what runs where.
CREATE TABLE accounts (
  account_id TEXT PRIMARY KEY,
  company_name TEXT NOT NULL CHECK (company_name <> ''),
  owner_email TEXT NOT NULL COLLATE NOCASE UNIQUE,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE releases (
  release TEXT PRIMARY KEY,
  schema_version INTEGER NOT NULL CHECK (schema_version > 0),
  upgrades_from TEXT NOT NULL,
  is_security INTEGER NOT NULL CHECK (is_security IN (0,1)),
  notes TEXT NOT NULL,
  archive_sha256 TEXT NOT NULL,
  channel TEXT NOT NULL CHECK (channel IN ('new','offered','withdrawn')),
  added_at INTEGER NOT NULL
) STRICT;

CREATE TABLE instances (
  instance_id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts,
  number INTEGER NOT NULL UNIQUE CHECK (number > 0),  -- never used again: numbers of its rate limits come from it
  name TEXT NOT NULL UNIQUE,                          -- of its Worker, its bucket and its address
  release TEXT REFERENCES releases,                   -- the one that works; NULL before the first and after the last
  ring INTEGER NOT NULL CHECK (ring BETWEEN 0 AND 3),
  door TEXT NOT NULL CHECK (door IN ('closed','read_only','open')),
  state TEXT NOT NULL CHECK (state IN ('making','running','deleted')),
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE operations (
  operation_id TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  kind TEXT NOT NULL CHECK (kind IN ('create','upgrade','roll_back','suspend','resume','delete')),
  release TEXT REFERENCES releases,
  step TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('running','done','failed','needs_person')),
  looks INTEGER NOT NULL,
  faults INTEGER NOT NULL,
  revision INTEGER NOT NULL,
  asked_by TEXT NOT NULL,
  begun_at INTEGER NOT NULL,
  due_at INTEGER,                                     -- of the next step; NULL when there is none
  ended_at INTEGER,
  CHECK ((kind IN ('upgrade','roll_back')) = (release IS NOT NULL)),
  CHECK ((state = 'running') = (due_at IS NOT NULL)),
  CHECK ((state IN ('done','failed')) = (ended_at IS NOT NULL))
) STRICT;
-- One that waits for a person also holds the next one up.
CREATE UNIQUE INDEX one_operation ON operations (instance_id) WHERE state IN ('running','needs_person');
CREATE INDEX operations_due ON operations (due_at) WHERE due_at IS NOT NULL;

CREATE TABLE operator_audit (
  audit_id INTEGER PRIMARY KEY AUTOINCREMENT,
  operator TEXT NOT NULL,
  action TEXT NOT NULL,
  subject TEXT,
  at INTEGER NOT NULL
) STRICT;
