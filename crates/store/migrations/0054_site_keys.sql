-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Of a website's own server. Each says by itself which site it is for and when it ends, so the key is
-- not kept. It opens nothing: it lets limits count the visitors behind that server.
CREATE TABLE site_keys (
  site_key_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  ended_at INTEGER
) STRICT;
