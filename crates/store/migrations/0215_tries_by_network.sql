-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

ALTER TABLE auth_challenges ADD COLUMN from_hash TEXT;
ALTER TABLE site_challenges ADD COLUMN from_hash TEXT;
