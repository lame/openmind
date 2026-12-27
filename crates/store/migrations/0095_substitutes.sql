-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Someone else is looked for to give a class. What is over tells who stood in for whom.
CREATE TABLE substitution_requests (
  substitution_id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions,
  instructor_id TEXT REFERENCES people,     -- who cannot give it; NULL: nobody was planned
  asked_by TEXT NOT NULL REFERENCES people,
  taken_by TEXT REFERENCES people,          -- whoever said yes first, or got it from a manager
  state TEXT NOT NULL CHECK (state IN ('open','waiting','found','over')),
  note TEXT NOT NULL,                       -- everyone who is asked can read it
  starts_at INTEGER NOT NULL,               -- the time they were asked for; for another one they are asked again
  warn_at INTEGER NOT NULL,                 -- when managers hear that nobody has said yes
  warned_at INTEGER,
  asked_at INTEGER NOT NULL,
  settled_at INTEGER,
  version INTEGER NOT NULL,
  CHECK ((state IN ('waiting','found')) = (taken_by IS NOT NULL)),
  CHECK ((state IN ('found','over')) = (settled_at IS NOT NULL))
) STRICT;
CREATE UNIQUE INDEX substitution_requests_one ON substitution_requests (session_id) WHERE state IN ('open','waiting');
CREATE INDEX substitution_requests_session ON substitution_requests (session_id);

-- Who said no, or was not accepted by a manager.
CREATE TABLE substitution_noes (
  substitution_id TEXT NOT NULL REFERENCES substitution_requests,
  person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL,
  PRIMARY KEY (substitution_id, person_id)
) STRICT, WITHOUT ROWID;

-- Who can give a class. A service without a row can be given by every instructor.
CREATE TABLE service_teachers (
  service_id TEXT NOT NULL REFERENCES services,
  person_id TEXT NOT NULL REFERENCES people,
  PRIMARY KEY (service_id, person_id)
) STRICT, WITHOUT ROWID;
