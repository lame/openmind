-- Pairs that look like one person and are not. The smaller id stands first.
CREATE TABLE people_apart (
  one_id TEXT NOT NULL REFERENCES people,
  two_id TEXT NOT NULL REFERENCES people,
  said_by TEXT NOT NULL REFERENCES people,
  said_at INTEGER NOT NULL,
  PRIMARY KEY (one_id, two_id),
  CHECK (one_id < two_id)
) STRICT, WITHOUT ROWID;

-- Finds the records that went into another.
CREATE INDEX people_merged ON people (merged_into) WHERE merged_into IS NOT NULL;
