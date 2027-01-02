-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.
-- What someone chose for their own home page. Without a row they see the start for their role.
CREATE TABLE favorites (
  person_id TEXT PRIMARY KEY REFERENCES people,
  keys_json TEXT NOT NULL,                  -- [Slug], in their order. Empty: they want none
  changed_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
