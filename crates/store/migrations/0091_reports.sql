-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- When a pass was over: its last good day, or the day of its last visit. No row: it can still be used,
-- or it was taken away. Kept because the last day of some passes only follows from their first visit.
CREATE TABLE pass_ends (
  entitlement_id TEXT PRIMARY KEY REFERENCES entitlements ON DELETE CASCADE,
  on_day TEXT NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX pass_ends_day ON pass_ends (on_day);

-- What reports read by day.
CREATE INDEX memberships_began ON memberships (studio_id, started_on);
CREATE INDEX memberships_over ON memberships (studio_id, end_on) WHERE end_on IS NOT NULL;
CREATE INDEX past_visits_day ON past_visits (import_id, on_day);
