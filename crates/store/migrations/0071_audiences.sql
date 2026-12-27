-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Who is in the list of people that a connected newsletter tool has. Only of people of the company:
-- an address that is nobody's here is never written down.
CREATE TABLE audience_links (
  connection_id TEXT NOT NULL REFERENCES connections,
  address TEXT NOT NULL,                    -- in small letters
  state TEXT NOT NULL CHECK (state IN ('on','left')),
  people_json TEXT NOT NULL,                -- Id<Person>[]: for whom it was sent. A no there is theirs, wherever they moved
  said_at INTEGER,                          -- the answer here that this stands for. NULL if it is nobody's any more
  left_at INTEGER,                          -- when they left, by the clock there
  content_hash TEXT NOT NULL,               -- of what was sent. Empty if it was not we who sent it
  refused_at INTEGER,                       -- this content was not taken. It is tried again hours later
  PRIMARY KEY (connection_id, address)
) STRICT, WITHOUT ROWID;

CREATE TABLE audience_reads (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  read_json TEXT NOT NULL                   -- AudienceRead: how far we have read what people chose there
) STRICT, WITHOUT ROWID;
