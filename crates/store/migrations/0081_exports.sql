-- Who took everything along, and when. The files are made while they are read, so nothing else is
-- kept of it.
CREATE TABLE exports (
  export_id TEXT PRIMARY KEY,
  by_person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX exports_at ON exports (at);
