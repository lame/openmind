-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A long form that someone began: what stood in its fields after the last step. It is nobody's record
-- yet, and only who typed it sees it. It goes once the form is finished, and after two months.
CREATE TABLE started_forms (
  person_id TEXT NOT NULL REFERENCES people,
  procedure TEXT NOT NULL,                  -- Procedure, closed set in code
  about TEXT NOT NULL,                      -- what the form is about, where there can be one for each; else empty
  step INTEGER NOT NULL CHECK (step > 0),   -- the one to go on with
  answers_json TEXT NOT NULL,               -- Answers
  version INTEGER NOT NULL,
  kept_at INTEGER NOT NULL,
  PRIMARY KEY (person_id, procedure, about)
) STRICT, WITHOUT ROWID;

-- Parts of the set-up that this company does not need. What is done is read from the studio itself.
CREATE TABLE left_out_steps (
  part TEXT PRIMARY KEY,                    -- Part, closed set in code
  person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
