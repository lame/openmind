-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The rows of the board, such as "Marketing", and the kinds of task, such as "Newsletter". The company
-- chooses both. One change writes the whole list, so both have one version.
CREATE TABLE board_settings (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  version INTEGER NOT NULL
) STRICT;
CREATE TABLE task_lanes (
  task_lane_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  position INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;
CREATE TABLE task_kinds (
  task_kind_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  minutes INTEGER NOT NULL CHECK (minutes > 0), -- what one usually takes
  position INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;

-- Something larger, which takes several tasks.
CREATE TABLE projects (
  project_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  name TEXT NOT NULL,
  led_by TEXT REFERENCES people,
  starts_on TEXT,
  due_on TEXT,
  state TEXT NOT NULL CHECK (state IN ('open','done','dropped')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX projects_studio ON projects (studio_id);

CREATE TABLE tasks (
  task_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  title TEXT NOT NULL,
  notes TEXT NOT NULL,
  task_lane_id TEXT REFERENCES task_lanes,  -- NULL: in no lane
  task_kind_id TEXT REFERENCES task_kinds,
  project_id TEXT REFERENCES projects,
  assigned_to TEXT REFERENCES people,       -- NULL: nobody yet
  state TEXT NOT NULL CHECK (state IN ('backlog','todo','in_progress','in_review','done','cancelled')),
  place INTEGER NOT NULL,                   -- its order in the column
  priority TEXT NOT NULL CHECK (priority IN ('high','medium','low')),
  review TEXT NOT NULL CHECK (review IN ('needed','not_needed')),
  starts_on TEXT,
  due_on TEXT,
  minutes INTEGER CHECK (minutes > 0),      -- NULL: what its kind usually takes
  created_at INTEGER NOT NULL,
  closed_at INTEGER,                        -- when it was done or cancelled
  version INTEGER NOT NULL,
  CHECK ((closed_at IS NOT NULL) = (state IN ('done','cancelled')))
) STRICT;
CREATE INDEX tasks_column ON tasks (studio_id, state, place);
CREATE INDEX tasks_closed ON tasks (studio_id, closed_at);
CREATE INDEX tasks_project ON tasks (project_id, state);

-- What was said about a task, and what was changed: from what, to what. Never changed itself.
CREATE TABLE task_log (
  task_log_id INTEGER PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks,
  person_id TEXT NOT NULL REFERENCES people,
  by_program INTEGER NOT NULL CHECK (by_program IN (0,1)), -- an agent did it for the person
  at INTEGER NOT NULL,
  what TEXT NOT NULL CHECK (what IN ('comment','made','state','title','notes','lane','kind','project','person','priority','review','starts_on','due_on','minutes')),
  was TEXT,
  is_now TEXT                               -- a value, an id, or the words of a comment
) STRICT;
CREATE INDEX task_log_task ON task_log (task_id, task_log_id);
