-- One run of a course or workshop that is sold and joined as a whole. Nothing wrote to the first
-- draft of this table, so there is nothing to keep. The product that sells it names it.
DROP TABLE course_runs;
CREATE TABLE course_runs (
  course_run_id TEXT PRIMARY KEY,
  service_id TEXT NOT NULL REFERENCES services,
  studio_id TEXT NOT NULL REFERENCES studios,
  capacity INTEGER NOT NULL CHECK (capacity > 0),
  join_until_at INTEGER NOT NULL,
  drop_in_allowed INTEGER NOT NULL CHECK (drop_in_allowed IN (0,1)),
  state TEXT NOT NULL CHECK (state IN ('draft','open','cancelled','finished')),
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX course_runs_studio ON course_runs (studio_id, state);
CREATE INDEX sessions_course ON sessions (course_run_id, starts_at) WHERE course_run_id IS NOT NULL;
