-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Who checked in by themselves, with their phone at the desk. It counts while it is of the same moment as
-- checked_in_at of the booking: once staff took it back, a later check-in is theirs.
CREATE TABLE own_check_ins (
  booking_id TEXT PRIMARY KEY REFERENCES bookings,
  at INTEGER NOT NULL
) STRICT;
