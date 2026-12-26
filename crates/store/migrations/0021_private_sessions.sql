-- When a person can be booked for appointments, or a room rented.
CREATE TABLE availability (
  availability_id TEXT PRIMARY KEY,
  resource_kind TEXT NOT NULL CHECK (resource_kind IN ('room','person')),
  resource_id TEXT NOT NULL,
  studio_id TEXT NOT NULL REFERENCES studios,
  weekday INTEGER CHECK (weekday BETWEEN 0 AND 6),
  on_day TEXT,
  from_time TEXT NOT NULL,
  until_time TEXT NOT NULL,
  open INTEGER NOT NULL CHECK (open IN (0,1)),
  CHECK ((weekday IS NULL) <> (on_day IS NULL))
) STRICT;
CREATE INDEX availability_resource ON availability (resource_kind, resource_id);

-- Rooms it may use. No row: no room is needed.
CREATE TABLE appointment_rooms (
  appointment_option_id TEXT NOT NULL REFERENCES appointment_options,
  room_id TEXT NOT NULL REFERENCES rooms,
  PRIMARY KEY (appointment_option_id, room_id)
) STRICT, WITHOUT ROWID;

-- Who gives it. A person can have their own price.
CREATE TABLE appointment_staff (
  appointment_option_id TEXT NOT NULL REFERENCES appointment_options,
  person_id TEXT NOT NULL REFERENCES people,
  own_product_id TEXT REFERENCES products,
  PRIMARY KEY (appointment_option_id, person_id)
) STRICT, WITHOUT ROWID;

-- How one person wants to be booked.
CREATE TABLE booking_rules (
  person_id TEXT PRIMARY KEY REFERENCES people,
  notice_minutes INTEGER NOT NULL CHECK (notice_minutes >= 0),
  days_ahead INTEGER NOT NULL CHECK (days_ahead BETWEEN 1 AND 365),
  start_every_minutes INTEGER NOT NULL CHECK (start_every_minutes IN (5,10,15,20,30,60)),
  most_a_day INTEGER CHECK (most_a_day > 0),
  gap_minutes INTEGER NOT NULL CHECK (gap_minutes >= 0),
  new_clients TEXT NOT NULL CHECK (new_clients IN ('at_once','ask_first','closed'))
) STRICT;
