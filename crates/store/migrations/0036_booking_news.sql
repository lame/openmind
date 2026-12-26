-- What people are still to be told about bookings. Rows are taken by the one effect that tells them.
CREATE TABLE booking_news (
  news_id INTEGER PRIMARY KEY,              -- in the order it happened
  person_id TEXT NOT NULL REFERENCES people, -- who is told
  booking_id TEXT NOT NULL REFERENCES bookings,
  audience TEXT NOT NULL CHECK (audience IN ('client','instructor')),
  news TEXT NOT NULL CHECK (news IN ('booked','place_given','place_offered','moved','cancelled','called_off')),
  was_json TEXT,                            -- Before: how the session was, if it changed
  effect_id TEXT,                           -- empty until it is being told
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX booking_news_person ON booking_news (person_id);
CREATE INDEX booking_news_booking ON booking_news (booking_id);

-- Those who chose for themselves when they are reminded. For anyone else the studio's rules count.
CREATE TABLE reminder_wishes (
  person_id TEXT PRIMARY KEY REFERENCES people,
  hours_before INTEGER NOT NULL CHECK (hours_before BETWEEN 0 AND 168) -- 0: never
) STRICT;
