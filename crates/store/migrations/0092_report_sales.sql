-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What reports read of the sales.
CREATE INDEX orders_sold ON orders (studio_id, paid_at) WHERE paid_at IS NOT NULL;
CREATE INDEX refunds_made ON refunds (created_at);

-- Staff who want the numbers of the reports by email.
CREATE TABLE report_emails (
  person_id TEXT PRIMARY KEY REFERENCES people,
  every TEXT NOT NULL CHECK (every IN ('week','month')),
  studio_id TEXT REFERENCES studios,        -- NULL: all that they may see
  sent_until TEXT NOT NULL                  -- the last day an email was about
) STRICT;
