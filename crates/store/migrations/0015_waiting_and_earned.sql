-- How someone who waits wants to pay, for when their turn comes. No row: with the best pass they have.
CREATE TABLE booking_wishes (
  booking_id TEXT PRIMARY KEY REFERENCES bookings,
  pays TEXT NOT NULL CHECK (pays IN ('pass','desk','pass_or_desk')),
  entitlement_id TEXT REFERENCES entitlements,
  CHECK ((pays = 'pass') = (entitlement_id IS NOT NULL))
) STRICT;

-- The uses that are final, so what was paid for them is earned. A row goes when the use is given back.
CREATE TABLE earned_uses (
  use_id TEXT PRIMARY KEY REFERENCES entitlement_uses,
  at INTEGER NOT NULL
) STRICT;

CREATE INDEX bookings_waiting ON bookings (session_id) WHERE state = 'waitlisted';
