-- Levels of clients, such as "Member" and "Gold". A higher rank is a better level.
CREATE TABLE client_levels (
  client_level_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  rank INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;
CREATE UNIQUE INDEX client_level_names ON client_levels (name COLLATE NOCASE) WHERE archived_at IS NULL;

-- Levels that staff gave by hand. The level of a membership is on its product, and is not copied here.
CREATE TABLE person_levels (
  person_level_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  client_level_id TEXT NOT NULL REFERENCES client_levels,
  last_day TEXT,                            -- NULL: until someone ends it
  given_by TEXT NOT NULL REFERENCES people,
  given_at INTEGER NOT NULL,
  ended_at INTEGER
) STRICT;
CREATE UNIQUE INDEX level_once ON person_levels (person_id, client_level_id) WHERE ended_at IS NULL;
