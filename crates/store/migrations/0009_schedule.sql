-- A session can point to a course that is sold, a private session or a live room. Those come with
-- later commands, but SQLite wants their tables now.
CREATE TABLE tax_rates (
  tax_rate_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  name TEXT NOT NULL,
  rate_millionths INTEGER NOT NULL CHECK (rate_millionths BETWEEN 0 AND 1000000), -- 8.875% is 88750
  from_on TEXT NOT NULL,
  until_on TEXT
) STRICT;

CREATE TABLE products (
  product_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  kind TEXT NOT NULL CHECK (kind IN ('drop_in','pack','membership','course','gift_card','retail','fee','rental')),
  copy_json TEXT NOT NULL,                  -- LocalizedCopy
  terms_json TEXT NOT NULL,                 -- ProductTerms, a tagged union by kind
  digital TEXT NOT NULL CHECK (digital IN ('none','one_to_one','group','recorded','mixed')),
  client_level_id TEXT REFERENCES client_levels, -- memberships only: the level it gives while it is active
  tax_rate_id TEXT REFERENCES tax_rates,
  on_sale INTEGER NOT NULL CHECK (on_sale IN (0,1)),
  version INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;

CREATE TABLE live_rooms (
  live_room_id TEXT PRIMARY KEY,
  mode TEXT NOT NULL CHECK (mode IN ('interactive','broadcast')),
  provider_ref TEXT UNIQUE,
  state TEXT NOT NULL CHECK (state IN ('planned','ready','live','closed','forgotten')),
  record INTEGER NOT NULL CHECK (record IN (0,1)),
  opens_at INTEGER NOT NULL,
  closes_at INTEGER NOT NULL
) STRICT;

-- Where a session happens when the instructor travels. Shown only to staff of that session.
CREATE TABLE client_places (
  client_place_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  label TEXT NOT NULL,
  address_sealed TEXT NOT NULL,
  travel_minutes INTEGER NOT NULL CHECK (travel_minutes >= 0), -- each way; added to the instructor's calendar
  archived_at INTEGER
) STRICT;

-- What can be booked: "60 minutes, one person, at the studio". Each option is sold by its own product.
CREATE TABLE appointment_options (
  appointment_option_id TEXT PRIMARY KEY,
  service_id TEXT NOT NULL REFERENCES services,
  product_id TEXT NOT NULL REFERENCES products,
  copy_json TEXT NOT NULL,                  -- LocalizedCopy
  minutes INTEGER NOT NULL CHECK (minutes > 0),
  people_max INTEGER NOT NULL CHECK (people_max BETWEEN 1 AND 50),
  place TEXT NOT NULL CHECK (place IN ('studio','client','online','other')),
  before_minutes INTEGER NOT NULL CHECK (before_minutes >= 0), -- set-up; blocks the calendar, not shown
  after_minutes INTEGER NOT NULL CHECK (after_minutes >= 0),
  way TEXT NOT NULL CHECK (way IN ('at_once','ask_first','staff_only')),
  pay TEXT NOT NULL CHECK (pay IN ('at_booking','deposit','after','invoice')),
  deposit_cents INTEGER CHECK (deposit_cents > 0),
  deposit_kept TEXT NOT NULL CHECK (deposit_kept IN ('never','late_or_no_show')),
  uses INTEGER NOT NULL CHECK (uses > 0),   -- pass uses for the whole session, however many people come
  position INTEGER NOT NULL,
  archived_at INTEGER,
  CHECK ((pay = 'deposit') = (deposit_cents IS NOT NULL))
) STRICT;

-- "Every Tuesday at 10 with Ana", until it is ended.
CREATE TABLE standing_appointments (
  standing_id TEXT PRIMARY KEY,
  appointment_option_id TEXT NOT NULL REFERENCES appointment_options,
  person_id TEXT NOT NULL REFERENCES people,
  instructor_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  room_id TEXT REFERENCES rooms,
  client_place_id TEXT REFERENCES client_places,
  weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
  every_weeks INTEGER NOT NULL CHECK (every_weeks BETWEEN 1 AND 8),
  local_time TEXT NOT NULL,
  from_on TEXT NOT NULL,
  until_on TEXT,
  made_until_on TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('active','paused','ended')),
  version INTEGER NOT NULL
) STRICT;

-- "Tuesdays and Thursdays at 09:30 from 5 January". Sessions are made from it ahead of time.
CREATE TABLE series (
  series_id TEXT PRIMARY KEY,
  service_id TEXT NOT NULL REFERENCES services,
  studio_id TEXT NOT NULL REFERENCES studios,
  room_id TEXT REFERENCES rooms,
  instructor_id TEXT REFERENCES people,
  weekdays INTEGER NOT NULL CHECK (weekdays BETWEEN 1 AND 127), -- bit 0 is Monday
  every_weeks INTEGER NOT NULL CHECK (every_weeks BETWEEN 1 AND 8),
  local_time TEXT NOT NULL,                 -- HH:MM on the studio's clock
  minutes INTEGER NOT NULL,
  capacity INTEGER NOT NULL,
  online_capacity INTEGER NOT NULL DEFAULT 0,
  from_on TEXT NOT NULL,
  until_on TEXT,
  made_until_on TEXT NOT NULL,
  version INTEGER NOT NULL
) STRICT;

-- One run of a course or workshop that is sold and joined as a whole.
CREATE TABLE course_runs (
  course_run_id TEXT PRIMARY KEY,
  service_id TEXT NOT NULL REFERENCES services,
  studio_id TEXT NOT NULL REFERENCES studios,
  product_id TEXT REFERENCES products,
  capacity INTEGER NOT NULL CHECK (capacity > 0),
  join_until_at INTEGER NOT NULL,
  drop_in_allowed INTEGER NOT NULL CHECK (drop_in_allowed IN (0,1)),
  state TEXT NOT NULL CHECK (state IN ('draft','open','cancelled','finished'))
) STRICT;

CREATE TABLE sessions (
  session_id TEXT PRIMARY KEY,
  service_id TEXT NOT NULL REFERENCES services,
  studio_id TEXT NOT NULL REFERENCES studios,
  series_id TEXT REFERENCES series,
  series_on TEXT,                           -- the day the rule gave; survives a move
  course_run_id TEXT REFERENCES course_runs,
  room_id TEXT REFERENCES rooms,
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  local_on TEXT NOT NULL,
  local_time TEXT NOT NULL,
  capacity INTEGER NOT NULL CHECK (capacity >= 0),
  online_capacity INTEGER NOT NULL DEFAULT 0 CHECK (online_capacity >= 0),
  state TEXT NOT NULL CHECK (state IN ('draft','open','cancelled','finished')),
  changed_fields INTEGER NOT NULL DEFAULT 0, -- bit set: fields a person changed, which the series no longer overwrites
  public_note_json TEXT,                    -- LocalizedText
  cancelled_reason TEXT,
  live_room_id TEXT REFERENCES live_rooms,
  appointment_option_id TEXT REFERENCES appointment_options, -- set for a private session
  standing_id TEXT REFERENCES standing_appointments,
  standing_on TEXT,                         -- the day the standing rule gave; survives a move
  place TEXT NOT NULL CHECK (place IN ('studio','client','online','other')),
  client_place_id TEXT REFERENCES client_places,
  place_note_sealed TEXT,                   -- where, when place is 'other'
  version INTEGER NOT NULL,
  CHECK (ends_at > starts_at),
  CHECK (place <> 'client' OR client_place_id IS NOT NULL),
  UNIQUE (series_id, series_on),
  UNIQUE (standing_id, standing_on)
) STRICT;
CREATE INDEX sessions_day ON sessions (studio_id, local_on, starts_at);
CREATE INDEX sessions_state ON sessions (state, ends_at);

-- What the public sees about an instructor. Separate from the person, who may not want to be public.
CREATE TABLE staff_profiles (
  person_id TEXT PRIMARY KEY REFERENCES people,
  slug TEXT NOT NULL UNIQUE,
  copy_json TEXT NOT NULL,                  -- LocalizedCopy: public name, short and long text
  photo_file_id TEXT REFERENCES files,
  position INTEGER NOT NULL,
  published INTEGER NOT NULL CHECK (published IN (0,1))
) STRICT;

CREATE TABLE session_staff (
  session_id TEXT NOT NULL REFERENCES sessions,
  person_id TEXT NOT NULL REFERENCES people,
  duty TEXT NOT NULL CHECK (duty IN ('lead','assistant','substitute')),
  replaces TEXT REFERENCES people,
  PRIMARY KEY (session_id, person_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX session_staff_person ON session_staff (person_id);

-- What a room or a person is taken by. The overlap check reads only this table.
CREATE TABLE allocations (
  allocation_id TEXT PRIMARY KEY,
  resource_kind TEXT NOT NULL CHECK (resource_kind IN ('room','person')),
  resource_id TEXT NOT NULL,
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,                 -- includes set-up and turnover time
  holder_kind TEXT NOT NULL CHECK (holder_kind IN ('session','rental','request','block','outside_calendar')),
  holder_id TEXT NOT NULL,
  hold_expires_at INTEGER,
  CHECK (ends_at > starts_at)
) STRICT;
CREATE INDEX allocations_resource ON allocations (resource_kind, resource_id, ends_at);
CREATE INDEX allocations_holder ON allocations (holder_kind, holder_id);
