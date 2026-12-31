-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE TABLE videos (
  video_id TEXT PRIMARY KEY,
  provider_ref TEXT NOT NULL UNIQUE,        -- its number at the service that keeps and streams it
  player TEXT,                              -- where that service plays it. NULL: not known yet
  copy_json TEXT NOT NULL,                  -- LocalizedCopy
  state TEXT NOT NULL CHECK (state IN ('uploading','processing','ready','failed','archived')),
  percent INTEGER NOT NULL CHECK (percent BETWEEN 0 AND 100), -- how much of it is made ready
  seconds INTEGER CHECK (seconds > 0),
  access TEXT NOT NULL CHECK (access IN ('everyone','chosen')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;

-- Who may watch one that is not for everyone: whoever has one of these now.
CREATE TABLE video_products (
  video_id TEXT NOT NULL REFERENCES videos,
  product_id TEXT NOT NULL REFERENCES products,
  PRIMARY KEY (video_id, product_id)
) STRICT, WITHOUT ROWID;

-- And these people, by name.
CREATE TABLE video_people (
  video_id TEXT NOT NULL REFERENCES videos,
  person_id TEXT NOT NULL REFERENCES people,
  PRIMARY KEY (video_id, person_id)
) STRICT, WITHOUT ROWID;

-- What a new video begins with.
CREATE TABLE video_usual (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  access_json TEXT NOT NULL                 -- VideoAccess, without people
) STRICT;
