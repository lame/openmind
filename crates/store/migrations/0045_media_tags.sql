-- Words to find a picture or clip by, in small letters.
CREATE TABLE media_tags (
  media_item_id TEXT NOT NULL REFERENCES media_items,
  name TEXT NOT NULL,
  PRIMARY KEY (media_item_id, name)
) STRICT, WITHOUT ROWID;
