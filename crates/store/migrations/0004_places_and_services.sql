-- `files` comes along because a service points to its picture, and SQLite wants the parent table.
CREATE TABLE locations (
  location_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  name TEXT NOT NULL,
  address_json TEXT NOT NULL,               -- PostalAddress
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE rooms (
  room_id TEXT PRIMARY KEY,
  location_id TEXT NOT NULL REFERENCES locations,
  name TEXT NOT NULL,
  capacity INTEGER NOT NULL CHECK (capacity > 0),
  rentable INTEGER NOT NULL DEFAULT 0 CHECK (rentable IN (0,1)),
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE files (
  file_id TEXT PRIMARY KEY,
  r2_key TEXT NOT NULL UNIQUE,
  purpose TEXT NOT NULL CHECK (purpose IN ('image','video_master','document','import','export')),
  media_type TEXT NOT NULL,
  bytes INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('public','signed','staff')),
  person_id TEXT REFERENCES people,         -- set when the file is about one person
  created_at INTEGER NOT NULL,
  delete_on TEXT
) STRICT;


CREATE TABLE services (
  service_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('class','course','workshop','appointment','rental')),
  slug TEXT NOT NULL UNIQUE,
  copy_json TEXT NOT NULL,                  -- LocalizedCopy: name, summary, description
  minutes INTEGER NOT NULL CHECK (minutes > 0),
  default_capacity INTEGER NOT NULL CHECK (default_capacity > 0),
  delivery TEXT NOT NULL CHECK (delivery IN ('in_person','online_one_to_one','online_group','hybrid')),
  image_file_id TEXT REFERENCES files,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;
