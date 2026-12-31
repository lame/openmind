-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.
ALTER TABLE tasks ADD COLUMN carried_from TEXT;
-- What waits in the backlog is not planned, so it has no days. The notes keep the ones it had, because
-- the log needs a person for each line.
UPDATE tasks SET
    notes = trim(notes || char(10, 10) || coalesce(starts_on || ' → ', '') || coalesce(due_on, ''),
      char(10) || ' '),
    starts_on = NULL, due_on = NULL, version = version + 1
  WHERE state = 'backlog' AND (starts_on IS NOT NULL OR due_on IS NOT NULL);
