-- Copies of this whole database, kept in a bucket.
CREATE TABLE backups (
  backup_id TEXT PRIMARY KEY,
  schema_version INTEGER NOT NULL,          -- the number of migrations the copy has seen
  state TEXT NOT NULL CHECK (state IN ('copying','checked','failed','expired')),
  size_bytes INTEGER NOT NULL DEFAULT 0,
  manifest_json TEXT,                       -- how many rows each table had, once it is checked
  trial TEXT CHECK (trial IN ('asked','equal','different')),
  tried_at INTEGER,                         -- when it was last restored in an empty database
  started_at INTEGER NOT NULL
) STRICT;
