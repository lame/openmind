-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The pictures of an email to a group. The first stands above the words, the others below.
CREATE TABLE campaign_pictures (
  campaign_id TEXT NOT NULL REFERENCES campaigns,
  place INTEGER NOT NULL CHECK (place > 0),
  media_item_id TEXT NOT NULL REFERENCES media_items,
  PRIMARY KEY (campaign_id, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX campaign_pictures_media ON campaign_pictures (media_item_id);

-- The same for an email that sends itself.
CREATE TABLE auto_email_pictures (
  studio_id TEXT NOT NULL,
  occasion TEXT NOT NULL,
  place INTEGER NOT NULL CHECK (place > 0),
  media_item_id TEXT NOT NULL REFERENCES media_items,
  PRIMARY KEY (studio_id, occasion, place),
  FOREIGN KEY (studio_id, occasion) REFERENCES auto_emails
) STRICT, WITHOUT ROWID;
CREATE INDEX auto_email_pictures_media ON auto_email_pictures (media_item_id);
