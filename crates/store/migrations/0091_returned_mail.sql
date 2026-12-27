-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Addresses that an email service could not reach for good. News and offers are not sent there until
-- a code to sign in with arrived. An address that nobody has any more is forgotten.
CREATE TABLE returned_mail (
  address TEXT PRIMARY KEY,                 -- as in contact_points
  since INTEGER NOT NULL
) STRICT;
