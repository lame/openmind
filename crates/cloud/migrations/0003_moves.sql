-- Moving a studio in or out: move_in operations that may wait for an operator, and what the last
-- look saw of a move on either side.

CREATE TABLE operations_new (
  operation_id TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  kind TEXT NOT NULL CHECK (kind IN ('create','upgrade','roll_back','suspend','resume','delete','move_in')),
  release TEXT REFERENCES releases,
  step TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('running','done','failed','needs_person','waiting')),
  looks INTEGER NOT NULL,
  faults INTEGER NOT NULL,
  revision INTEGER NOT NULL,
  asked_by TEXT NOT NULL,
  begun_at INTEGER NOT NULL,
  due_at INTEGER,                                     -- of the next step; NULL when there is none
  ended_at INTEGER,
  last_fault TEXT,
  CHECK ((kind IN ('upgrade','roll_back')) = (release IS NOT NULL)),
  CHECK ((state = 'running') = (due_at IS NOT NULL)),
  CHECK ((state IN ('done','failed')) = (ended_at IS NOT NULL))
) STRICT;

INSERT INTO operations_new
  (operation_id, instance_id, kind, release, step, state, looks, faults, revision,
   asked_by, begun_at, due_at, ended_at, last_fault)
SELECT operation_id, instance_id, kind, release, step, state, looks, faults, revision,
       asked_by, begun_at, due_at, ended_at, last_fault
FROM operations ORDER BY rowid;

DROP TABLE operations;
ALTER TABLE operations_new RENAME TO operations;

-- One that waits for a person or an operator also holds the next one up.
CREATE UNIQUE INDEX one_operation ON operations (instance_id) WHERE state IN ('running','needs_person','waiting');
CREATE INDEX operations_due ON operations (due_at) WHERE due_at IS NOT NULL;

ALTER TABLE instances ADD COLUMN moved_at INTEGER;
ALTER TABLE instances ADD COLUMN moved_to TEXT;

ALTER TABLE health ADD COLUMN moving_side TEXT CHECK (moving_side IS NULL OR moving_side IN ('old','new'));
ALTER TABLE health ADD COLUMN moving_state TEXT;
ALTER TABLE health ADD COLUMN moving_to TEXT;
ALTER TABLE health ADD COLUMN moving_may_be_deleted INTEGER NOT NULL DEFAULT 0 CHECK (moving_may_be_deleted IN (0,1));
