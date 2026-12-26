-- Pictures for posts. The bytes are in the bucket: docs/design/14-marketing-hub.md.

CREATE TABLE media_items (
  media_item_id TEXT PRIMARY KEY,
  file_id TEXT NOT NULL UNIQUE REFERENCES files,
  title TEXT NOT NULL,
  alt_text TEXT NOT NULL,                   -- what a screen reader says, empty until someone writes it
  people TEXT NOT NULL CHECK (people IN ('nobody','agreed','not_asked_yet')),
  credit TEXT NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;
