-- The websites of the company that use Openmind.
CREATE TABLE sites (
  site_id TEXT PRIMARY KEY,
  studio_id TEXT REFERENCES studios,        -- NULL: the whole company
  name TEXT NOT NULL,
  origins_json TEXT NOT NULL,               -- list of whole origins, each in one site only
  returns_json TEXT NOT NULL,               -- list of whole addresses the hosted page may send someone back to
  allows_json TEXT NOT NULL,                -- SiteAllows: sign_in, payment
  created_at INTEGER NOT NULL,
  removed_at INTEGER,                       -- the row stays, because orders name it
  version INTEGER NOT NULL
) STRICT;
