-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Each person connects one calendar of their own.
CREATE UNIQUE INDEX one_own_calendar ON connections (person_id)
  WHERE service = 'google_calendar' AND person_id IS NOT NULL AND state <> 'removed';

-- When someone works on tasks, by the clock of the company. Without a row, as most offices do.
CREATE TABLE work_hours (
  person_id TEXT PRIMARY KEY REFERENCES people,
  hours_json TEXT NOT NULL                  -- WorkHours
) STRICT;

CREATE TABLE own_calendars (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  looked_at INTEGER NOT NULL,               -- when it was last compared with what the person has there
  seen_hash TEXT NOT NULL                   -- of the tasks, classes and hours that it was compared with
) STRICT;

-- Times for tasks, in the calendar of a person.
CREATE TABLE task_blocks (
  connection_id TEXT NOT NULL REFERENCES connections,
  outside_event TEXT NOT NULL,
  task_id TEXT NOT NULL,                    -- no reference: what is there of a task that is gone has to go too
  title TEXT NOT NULL,                      -- as it was sent
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('ours','theirs','gone','leaving')),
  PRIMARY KEY (connection_id, outside_event)
) STRICT, WITHOUT ROWID;
