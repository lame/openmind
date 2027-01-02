-- The pages of a form that was signed on paper, as the desk scanned them. Each file names the client
-- too, so it goes with everything else about them, also in a release from before this table.
CREATE TABLE form_pages (
  form_answer_id TEXT NOT NULL REFERENCES form_answers ON DELETE CASCADE,
  place INTEGER NOT NULL CHECK (place > 0),
  page_file_id TEXT NOT NULL UNIQUE REFERENCES files ON DELETE CASCADE,
  PRIMARY KEY (form_answer_id, place)
) STRICT, WITHOUT ROWID;
