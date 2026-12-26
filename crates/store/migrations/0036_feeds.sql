-- Posts of a channel on the studio's own website.
CREATE TABLE social_feeds (
  feed_id TEXT PRIMARY KEY,
  channel_id TEXT NOT NULL REFERENCES channels,
  name TEXT NOT NULL,
  hashtag TEXT,                             -- only posts with it; small letters, no sign
  most INTEGER NOT NULL CHECK (most BETWEEN 1 AND 24),
  layout TEXT NOT NULL CHECK (layout IN ('grid','row')),
  version INTEGER NOT NULL
) STRICT;
CREATE TABLE social_feed_hidden (
  feed_id TEXT NOT NULL REFERENCES social_feeds,
  social_post_id TEXT NOT NULL REFERENCES social_posts,
  PRIMARY KEY (feed_id, social_post_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX social_posts_published ON social_posts (channel_id, published_at)
  WHERE state = 'published';
-- A small copy of a picture, for lists and websites. The browser of whoever adds it makes it.
CREATE TABLE small_pictures (
  media_item_id TEXT PRIMARY KEY REFERENCES media_items,
  small_file_id TEXT NOT NULL UNIQUE REFERENCES files
) STRICT, WITHOUT ROWID;
