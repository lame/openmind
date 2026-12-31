-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.
-- SQLite can't change a CHECK, so the table is made anew. Lines point to lines, which may point to nothing
-- until the rows are back.
PRAGMA defer_foreign_keys = ON;
CREATE TABLE time_lines_before AS SELECT * FROM time_lines;
DROP TABLE time_lines;
CREATE TABLE time_lines (
  time_line_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  day TEXT NOT NULL,
  task_id TEXT REFERENCES tasks,            -- NULL: something else, which the note says
  minutes INTEGER NOT NULL CHECK (minutes BETWEEN 1 AND 1440),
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
INSERT INTO time_lines (time_line_id, studio_id, person_id, day, task_id, minutes, note, replaces,
    written_by, written_at, removed_by, removed_at)
  SELECT time_line_id, studio_id, person_id, day, task_id, minutes, note, replaces,
    written_by, written_at, removed_by, removed_at
  FROM time_lines_before ORDER BY rowid;
DROP TABLE time_lines_before;
