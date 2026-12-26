-- "Every Tuesday at 10 with Ana", until it is ended. Nothing wrote to the first draft
-- of this table, so there is nothing to keep.
DROP TABLE standing_appointments;
CREATE TABLE standing_appointments (
  standing_id TEXT PRIMARY KEY,
  appointment_option_id TEXT NOT NULL REFERENCES appointment_options,
  person_id TEXT NOT NULL REFERENCES people,
  instructor_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  room_id TEXT REFERENCES rooms,            -- the usual one; another is taken when it is not free
  client_place_id TEXT REFERENCES client_places,
  weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
  every_weeks INTEGER NOT NULL CHECK (every_weeks BETWEEN 1 AND 8),
  local_time TEXT NOT NULL,
  from_on TEXT NOT NULL,
  until_on TEXT,                            -- the last day; before from_on when it never took place
  made_until_on TEXT NOT NULL,
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX standing_instructor ON standing_appointments (instructor_id);
CREATE INDEX standing_room ON standing_appointments (room_id);
CREATE INDEX standing_person ON standing_appointments (person_id);
CREATE INDEX sessions_standing ON sessions (starts_at) WHERE standing_id IS NOT NULL;
