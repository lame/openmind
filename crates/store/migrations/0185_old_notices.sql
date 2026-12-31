-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What the old system told by itself of bookings and cancels. Never a name or an email.
CREATE TABLE old_notices (
  import_id TEXT NOT NULL REFERENCES imports,
  message_id TEXT NOT NULL,                 -- its own number, so one that comes twice counts once
  kind TEXT NOT NULL CHECK (kind IN ('booked','cancelled','unknown')),
  class_id TEXT,                            -- these three as the old system calls them
  who TEXT,
  booking_id TEXT,
  at INTEGER,                               -- when it was done there
  late INTEGER CHECK (late IN (0,1)),       -- NULL: nobody said
  places INTEGER,
  taken INTEGER,
  fields_json TEXT,                         -- of an unknown shape: the names of its fields, no values
  heard_at INTEGER NOT NULL,
  PRIMARY KEY (import_id, message_id),
  CHECK ((kind = 'unknown') = (at IS NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX old_notices_class ON old_notices (import_id, class_id, who);
CREATE INDEX old_notices_booking ON old_notices (import_id, booking_id) WHERE booking_id IS NOT NULL;
CREATE INDEX old_notices_heard ON old_notices (import_id, heard_at);
CREATE INDEX old_notices_unknown ON old_notices (import_id, heard_at) WHERE kind = 'unknown';

-- A booking that a reading found new, and of which no notice had come.
CREATE TABLE unheard_bookings (
  import_id TEXT NOT NULL REFERENCES imports,
  outside_id TEXT NOT NULL,
  found_at INTEGER NOT NULL,
  PRIMARY KEY (import_id, outside_id)
) STRICT, WITHOUT ROWID;
