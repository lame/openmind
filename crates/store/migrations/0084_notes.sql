-- What staff write down about a client, and for whom.
CREATE TABLE notes (
  note_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT REFERENCES studios,
  session_id TEXT REFERENCES sessions,
  audience TEXT NOT NULL CHECK (audience IN ('all_staff','managers','instructors')),
  sensitive INTEGER NOT NULL CHECK (sensitive IN (0,1)),
  body TEXT NOT NULL,
  author_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  kind TEXT NOT NULL DEFAULT 'note' CHECK (kind IN ('note','goal')),
  file_id TEXT REFERENCES files,
  pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0,1)),
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX notes_person ON notes (person_id, created_at);
