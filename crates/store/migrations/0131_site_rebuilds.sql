-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What starts the build of an outside site.
CREATE TABLE site_rebuilds (
  site_id TEXT PRIMARY KEY REFERENCES sites,
  hook_sealed TEXT NOT NULL,                -- an address. Whoever knows it can start the build
  host TEXT NOT NULL,                       -- what is shown of it
  seen TEXT,                                -- the mark of the snapshot when it was last started
  asked_at INTEGER,
  went_well INTEGER CHECK (went_well IN (0,1)) -- NULL: no answer yet
) STRICT, WITHOUT ROWID;
