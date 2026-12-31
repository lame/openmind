-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A bill that is paid in the payment box of a website. It stays owed whatever happens there, so
-- the box has an end of its own. The newest opening is in place of the one before.
CREATE TABLE box_bills (
  order_id TEXT PRIMARY KEY REFERENCES box_orders,
  site_id TEXT NOT NULL REFERENCES sites,
  origin TEXT NOT NULL,                     -- the page it was opened on
  ends_at INTEGER NOT NULL,                 -- also names the one ticket that is good
  tries_before INTEGER NOT NULL CHECK (tries_before >= 0) -- payments of the bill before this opening
) STRICT, WITHOUT ROWID;
