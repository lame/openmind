CREATE TABLE forms (
  form_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('waiver','intake')),
  name TEXT NOT NULL,                       -- what staff call it
  for_everything INTEGER NOT NULL CHECK (for_everything IN (0,1)), -- if not, see service_forms
  edition INTEGER,                          -- the one that is asked for; empty until it is published
  counts_from INTEGER,                      -- answers to an edition before this one count no longer
  version INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;

-- What people signed stays as they saw it: an edition never changes after it is published.
CREATE TABLE form_editions (
  form_id TEXT NOT NULL REFERENCES forms,
  edition INTEGER NOT NULL,
  body_json TEXT NOT NULL,                  -- FormBody, by locale
  valid_days INTEGER CHECK (valid_days > 0),
  published_at INTEGER,
  PRIMARY KEY (form_id, edition)
) STRICT, WITHOUT ROWID;

CREATE TABLE form_answers (
  form_answer_id TEXT PRIMARY KEY,
  form_id TEXT NOT NULL,
  edition INTEGER NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  signed_by TEXT REFERENCES people,         -- the guardian, for a child; empty if it was on paper
  noted_by TEXT REFERENCES people,          -- who saw the paper
  answers_sealed TEXT,                      -- Answers; empty on paper, and once they are forgotten
  signed_name TEXT,
  signed_at INTEGER NOT NULL,
  expires_at INTEGER,
  document_file_id TEXT REFERENCES files,
  FOREIGN KEY (form_id, edition) REFERENCES form_editions (form_id, edition)
) STRICT;
CREATE INDEX form_answers_person ON form_answers (person_id, form_id);
CREATE INDEX form_answers_old ON form_answers (signed_at) WHERE answers_sealed IS NOT NULL;

CREATE TABLE service_forms (
  service_id TEXT NOT NULL REFERENCES services,
  form_id TEXT NOT NULL REFERENCES forms,
  PRIMARY KEY (service_id, form_id)
) STRICT, WITHOUT ROWID;
