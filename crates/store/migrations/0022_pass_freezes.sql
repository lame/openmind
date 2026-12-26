-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A pass that nobody can use for a while. It then lasts longer by these days.
CREATE TABLE entitlement_freezes (
  entitlement_id TEXT NOT NULL REFERENCES entitlements,
  from_on TEXT NOT NULL,
  until_on TEXT,                            -- NULL while it lasts
  PRIMARY KEY (entitlement_id, from_on)
) STRICT, WITHOUT ROWID;
