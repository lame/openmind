-- What a person is found by: each word of the name in plain small letters, the email, and the phone
-- number with its last 10, 7 and 4 digits. Written together with the name and the contact points.
CREATE TABLE person_words (
  word TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  PRIMARY KEY (word, person_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX person_words_person ON person_words (person_id, word);

CREATE TABLE tags (
  tag_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  color TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('person','content')),
  rule_json TEXT,                           -- SegmentRule: the tag is kept by a rule, not by hand
  archived_at INTEGER
) STRICT;
CREATE UNIQUE INDEX tags_name ON tags (kind, name COLLATE NOCASE) WHERE archived_at IS NULL;

CREATE TABLE person_tags (
  person_id TEXT NOT NULL REFERENCES people,
  tag_id TEXT NOT NULL REFERENCES tags,
  source TEXT NOT NULL CHECK (source IN ('staff','rule','import')),
  added_by TEXT REFERENCES people,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (person_id, tag_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX person_tags_tag ON person_tags (tag_id);
