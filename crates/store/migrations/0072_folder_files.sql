-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The files that a connected drive has from us.
CREATE TABLE folder_files (
  connection_id TEXT NOT NULL REFERENCES connections,
  file_key TEXT NOT NULL,                   -- what it is, such as 'money/<merchant>/2026-11'
  outside_file TEXT,                        -- its id there. NULL while there is nothing to say
  content_hash TEXT NOT NULL,               -- of what was sent. Empty until we know that it arrived
  is_final INTEGER NOT NULL CHECK (is_final IN (0,1)), -- it never changes again, or a person removed it there
  checked_at INTEGER NOT NULL,              -- when it was last compared with what we have here
  refused_at INTEGER,                       -- this content was not taken. It is tried again hours later
  PRIMARY KEY (connection_id, file_key)
) STRICT, WITHOUT ROWID;
