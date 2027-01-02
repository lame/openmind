-- The photo of a person, for the staff who see them at the desk. One each. Its file names them too, so
-- it goes with everything else about them, also in a release from before this table.
CREATE TABLE person_photos (
  person_id TEXT PRIMARY KEY REFERENCES people,
  photo_file_id TEXT NOT NULL UNIQUE REFERENCES files ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX files_person ON files (person_id) WHERE person_id IS NOT NULL;
