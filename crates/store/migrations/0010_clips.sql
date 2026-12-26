-- Clips for posts, which come in parts: docs/design/14-marketing-hub.md.

CREATE TABLE clips (                        -- what a video has beside its file
  file_id TEXT PRIMARY KEY REFERENCES files,
  seconds INTEGER NOT NULL,
  part_bytes INTEGER NOT NULL               -- every part but the last is this long
) STRICT;
CREATE TABLE clip_uploads (                 -- gone once the clip is ready, or after a day
  file_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  bytes INTEGER NOT NULL,
  part_bytes INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('open','given_up'))
) STRICT;
CREATE TABLE clip_upload_parts (
  file_id TEXT NOT NULL REFERENCES clip_uploads,
  number INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('coming','here')),
  since INTEGER NOT NULL,
  PRIMARY KEY (file_id, number)
) STRICT;
