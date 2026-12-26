-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The hours someone works outside of classes and the front desk. A week begins when its first line is
-- written.
CREATE TABLE time_weeks (
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  monday TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('open','sent','approved')),
  reason TEXT,                              -- why it is longer than the longest week should be
  returned_because TEXT,
  sent_at INTEGER,
  decided_by TEXT REFERENCES people,        -- who approved it, or gave it back
  decided_at INTEGER,
  version INTEGER NOT NULL,
  PRIMARY KEY (studio_id, person_id, monday)
) STRICT;
CREATE INDEX time_weeks_waiting ON time_weeks (studio_id, state, monday);

-- A line is never changed or deleted: a new one takes its place, and the old one is taken away. So all
-- that was ever written is still here.
CREATE TABLE time_lines (
  time_line_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  day TEXT NOT NULL,
  task_id TEXT REFERENCES tasks,            -- NULL: something else, which the note says
  minutes INTEGER NOT NULL CHECK (minutes BETWEEN 15 AND 1440 AND minutes % 15 = 0),
  note TEXT NOT NULL,
  replaces TEXT REFERENCES time_lines,
  written_by TEXT NOT NULL REFERENCES people,
  written_at INTEGER NOT NULL,
  removed_by TEXT REFERENCES people,
  removed_at INTEGER,
  CHECK (task_id IS NOT NULL OR note <> ''),
  CHECK ((removed_at IS NULL) = (removed_by IS NULL))
) STRICT;
CREATE INDEX time_lines_day ON time_lines (person_id, day) WHERE removed_at IS NULL;
CREATE INDEX time_lines_studio ON time_lines (studio_id, day) WHERE removed_at IS NULL;
CREATE INDEX time_lines_task ON time_lines (task_id, minutes) WHERE removed_at IS NULL;

CREATE TABLE hour_limits (
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  usual_minutes INTEGER,
  most_minutes INTEGER,                     -- more than this needs a reason
  PRIMARY KEY (studio_id, person_id)
) STRICT;

CREATE TABLE pay_periods (
  studio_id TEXT PRIMARY KEY REFERENCES studios,
  first_monday TEXT NOT NULL,               -- of any one of them
  weeks INTEGER NOT NULL CHECK (weeks BETWEEN 1 AND 5)
) STRICT;
