-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What reports read by day.
CREATE INDEX memberships_began ON memberships (studio_id, started_on);
CREATE INDEX memberships_over ON memberships (studio_id, end_on) WHERE end_on IS NOT NULL;
CREATE INDEX past_visits_day ON past_visits (import_id, on_day);
