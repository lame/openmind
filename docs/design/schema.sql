-- Openmind company instance: the whole database, held in one SQLite Durable Object ("CompanyStore").
-- This file is the design's target shape. In code it is split into numbered, once-only migrations,
-- and a test proves that running them all gives exactly this shape.
--
-- Conventions
--   *_id      TEXT, prefixed sortable id made by the IdSource port (per_..., ses_...)
--   *_at      INTEGER, UTC instant in epoch milliseconds
--   *_on      TEXT, calendar day YYYY-MM-DD. Whose clock: a row with a studio_id uses the studio's zone;
--             every other row that has a merchant uses merchants.time_zone (billing, passes, books, tax,
--             pay, payouts). Books, expenses and pay always use the merchant's, also where a studio is named.
--             A person's birth date has no zone.
--   *_cents   INTEGER, minor units of the owning merchant's currency; *_bps is basis points
--   *_json    TEXT, one versioned Rust type, named in the comment; never queried by its contents
--   Every enum is a closed CHECK list, mirrored by a Rust enum. A test compares the two.

PRAGMA foreign_keys = ON;

---------------------------------------------------------------- company and places
CREATE TABLE company (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  company_id TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  default_locale TEXT NOT NULL,
  brand_json TEXT NOT NULL,                 -- Brand
  policy_json TEXT NOT NULL,                -- CompanyPolicy (retention, quiet hours, message caps)
  version INTEGER NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;

-- A legal entity that takes money. A one-studio company has one; a franchise has one per franchisee.
CREATE TABLE merchants (
  merchant_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  currency TEXT NOT NULL CHECK (length(currency) = 3),
  time_zone TEXT NOT NULL,                  -- the clock for billing days, pass expiry, months and tax
  tax_mode TEXT NOT NULL CHECK (tax_mode IN ('none','exclusive','inclusive')),
  -- setup: being filled in. shadow: imported and followed, the old system still runs the studio.
  -- Only a live merchant may message, charge, expire, promote, mark no-shows or post to the journal.
  state TEXT NOT NULL CHECK (state IN ('setup','shadow','live','paused')),
  live_from_at INTEGER,
  created_at INTEGER NOT NULL,
  CHECK ((state IN ('live','paused')) = (live_from_at IS NOT NULL))
) STRICT;

-- The lines of a merchant that changes over one line at a time. Without rows, all of it goes with
-- the state of the merchant.
CREATE TABLE merchant_lines (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  line TEXT NOT NULL CHECK (line IN ('workshops','private_sessions','classes')),
  live_from_at INTEGER,                     -- since when it runs here. NULL: it follows the old system
  signed_json TEXT,                         -- SignedOff: what a person signed when it changed over
  PRIMARY KEY (merchant_id, line)
) STRICT, WITHOUT ROWID;

CREATE TABLE studios (
  studio_id TEXT PRIMARY KEY,
  style TEXT NOT NULL CHECK (style IN ('classes','private','both')), -- what the first screens show; never what is possible
  merchant_id TEXT NOT NULL REFERENCES merchants,
  slug TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  time_zone TEXT NOT NULL,                  -- IANA name, checked by jiff
  locale TEXT NOT NULL,
  policy_json TEXT NOT NULL,                -- StudioPolicy (booking window, cancellation, waitlist)
  state TEXT NOT NULL CHECK (state IN ('setup','open','closed')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE locations (
  location_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  name TEXT NOT NULL,
  address_json TEXT NOT NULL,               -- PostalAddress
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE rooms (
  room_id TEXT PRIMARY KEY,
  location_id TEXT NOT NULL REFERENCES locations,
  name TEXT NOT NULL,
  capacity INTEGER NOT NULL CHECK (capacity > 0),
  rentable INTEGER NOT NULL DEFAULT 0 CHECK (rentable IN (0,1)),
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE tax_rates (
  tax_rate_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  name TEXT NOT NULL,
  rate_millionths INTEGER NOT NULL CHECK (rate_millionths BETWEEN 0 AND 1000000), -- 8.875% is 88750
  from_on TEXT NOT NULL,
  until_on TEXT
) STRICT;

---------------------------------------------------------------- people and access
-- Everyone: clients, guardians, children, instructors, staff. One row per human.
CREATE TABLE people (
  person_id TEXT PRIMARY KEY,
  given_name TEXT NOT NULL,
  family_name TEXT NOT NULL,
  pronouns TEXT,
  born_on TEXT,
  locale TEXT,
  home_studio_id TEXT REFERENCES studios,
  state TEXT NOT NULL CHECK (state IN ('active','archived','merged','erased')),
  merged_into TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  CHECK ((state = 'merged') = (merged_into IS NOT NULL))
) STRICT;
CREATE INDEX people_name ON people (family_name COLLATE NOCASE, given_name COLLATE NOCASE, person_id);

-- An address can be shared by a family; only one person can sign in with it.
CREATE TABLE contact_points (
  contact_point_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  kind TEXT NOT NULL CHECK (kind IN ('email','phone')),
  value TEXT NOT NULL,                      -- normalised: lower-case email or E.164
  sign_in INTEGER NOT NULL DEFAULT 0 CHECK (sign_in IN (0,1)),
  is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0,1)),
  verified_at INTEGER,
  -- By staff, or from another record, after the person was here. While a card or answers to forms
  -- are kept, it opens nothing until it is proven, or a manager lets the person in with it.
  added_later INTEGER NOT NULL DEFAULT 0 CHECK (added_later IN (0,1)),
  UNIQUE (person_id, kind, value)
) STRICT;
CREATE UNIQUE INDEX contact_sign_in ON contact_points (kind, value) WHERE sign_in = 1;
CREATE UNIQUE INDEX contact_primary ON contact_points (person_id, kind) WHERE is_primary = 1;
CREATE INDEX contact_value ON contact_points (kind, value);

-- What a person is found by: each word of the name in plain small letters, the email, and the phone
-- number with its last 10, 7 and 4 digits. Written together with the name and the contact points.
CREATE TABLE person_words (
  word TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  PRIMARY KEY (word, person_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX person_words_person ON person_words (person_id, word);

CREATE TABLE guardianships (
  guardian_id TEXT NOT NULL REFERENCES people,
  dependent_id TEXT NOT NULL REFERENCES people,
  can_book INTEGER NOT NULL CHECK (can_book IN (0,1)),
  can_pay INTEGER NOT NULL CHECK (can_pay IN (0,1)),
  -- The guardian worked here when it was set. It ends with their last role.
  with_role INTEGER NOT NULL DEFAULT 0 CHECK (with_role IN (0,1)),
  PRIMARY KEY (guardian_id, dependent_id),
  CHECK (guardian_id <> dependent_id)
) STRICT, WITHOUT ROWID;

-- Pairs that look like one person and are not. The smaller id stands first.
CREATE TABLE people_apart (
  one_id TEXT NOT NULL REFERENCES people,
  two_id TEXT NOT NULL REFERENCES people,
  said_by TEXT NOT NULL REFERENCES people,
  said_at INTEGER NOT NULL,
  PRIMARY KEY (one_id, two_id),
  CHECK (one_id < two_id)
) STRICT, WITHOUT ROWID;

-- Finds the records that went into another.
CREATE INDEX people_merged ON people (merged_into) WHERE merged_into IS NOT NULL;

-- A role the company made itself, with the permissions it chose, such as "Weekend desk".
CREATE TABLE custom_roles (
  custom_role_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  permissions_json TEXT NOT NULL,           -- list of Permission; never one that is only for owners and admins
  version INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;
CREATE UNIQUE INDEX custom_role_names ON custom_roles (name COLLATE NOCASE) WHERE archived_at IS NULL;

-- A role is held in one scope: the whole company or one studio.
CREATE TABLE role_grants (
  role_grant_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  role TEXT NOT NULL CHECK (role IN ('owner','admin','manager','front_desk','instructor','bookkeeper','marketer','custom')),
  custom_role_id TEXT REFERENCES custom_roles,
  studio_id TEXT REFERENCES studios,        -- NULL: the whole company
  granted_by TEXT REFERENCES people,
  granted_at INTEGER NOT NULL,
  revoked_at INTEGER,
  CHECK (role NOT IN ('owner','admin') OR studio_id IS NULL),
  CHECK ((role = 'custom') = (custom_role_id IS NOT NULL))
) STRICT;
CREATE UNIQUE INDEX role_once ON role_grants (person_id, role, coalesce(custom_role_id, ''), coalesce(studio_id, '')) WHERE revoked_at IS NULL;

-- Levels of clients, such as "Member" and "Gold". A higher rank is a better level.
CREATE TABLE client_levels (
  client_level_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  rank INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;
CREATE UNIQUE INDEX client_level_names ON client_levels (name COLLATE NOCASE) WHERE archived_at IS NULL;

-- Levels that staff gave by hand. The level of a membership is on its product, and is not copied here.
CREATE TABLE person_levels (
  person_level_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  client_level_id TEXT NOT NULL REFERENCES client_levels,
  last_day TEXT,                            -- NULL: until someone ends it
  given_by TEXT NOT NULL REFERENCES people,
  given_at INTEGER NOT NULL,
  ended_at INTEGER
) STRICT;
CREATE UNIQUE INDEX level_once ON person_levels (person_id, client_level_id) WHERE ended_at IS NULL;

CREATE TABLE auth_challenges (
  challenge_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN (
    'set_up','email_code','password','second_step','passkey_register','passkey_sign_in','outside_sign_in','connect_app','new_address')),
  subject_hash TEXT NOT NULL,
  data_json TEXT,                           -- ChallengeData. The code itself is not stored: it is worked out from the id and the root key
  attempts_left INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER,
  from_hash TEXT                            -- a code: of the address together with the network that asked for it
) STRICT;
CREATE INDEX auth_challenges_expiry ON auth_challenges (expires_at);

-- People whom staff keep out. Whoever stands here signs in nowhere, in no way.
CREATE TABLE sign_in_blocks (
  person_id TEXT PRIMARY KEY REFERENCES people,
  reason TEXT NOT NULL,                     -- for colleagues. The person is not told it
  blocked_by TEXT REFERENCES people,        -- NULL: not known any more, after a restore
  blocked_at INTEGER NOT NULL
) STRICT;

CREATE TABLE passwords (
  person_id TEXT PRIMARY KEY REFERENCES people,
  hash TEXT NOT NULL,                       -- Argon2id with its cost and salt
  changed_at INTEGER NOT NULL
) STRICT;

CREATE TABLE passkeys (
  credential_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  public_key TEXT NOT NULL,
  sign_count INTEGER NOT NULL,
  label TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER
) STRICT;
CREATE INDEX passkeys_person ON passkeys (person_id);

CREATE TABLE sign_in_providers (           -- other services that people may sign in with
  provider TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  secret_sealed TEXT NOT NULL,
  changed_at INTEGER NOT NULL
) STRICT;

-- The variables and secrets that were set in the app. What is missing here is what the deployment
-- was given at Cloudflare.
CREATE TABLE variables (
  name TEXT NOT NULL,                       -- Variable, such as RESEND_KEY
  place TEXT NOT NULL,                      -- live, test, or test/<name of one test deployment>
  value_sealed TEXT NOT NULL,               -- all of them, so that nobody has to know which are secret
  changed_by TEXT NOT NULL REFERENCES people,
  changed_at INTEGER NOT NULL,
  PRIMARY KEY (name, place)
) STRICT;

CREATE TABLE test_deployments (
  name TEXT PRIMARY KEY,
  seen_at INTEGER                           -- when it last asked for its values; NULL: never yet
) STRICT;

-- With it a test deployment asks the live one for its values.
CREATE TABLE test_key (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  key_hash TEXT NOT NULL,
  made_at INTEGER NOT NULL
) STRICT;

CREATE TABLE outside_identities (          -- who someone is at another service
  provider TEXT NOT NULL,
  subject TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (provider, subject)
) STRICT;
CREATE INDEX outside_identities_person ON outside_identities (person_id);

CREATE TABLE authenticators (              -- six digits from an app
  person_id TEXT PRIMARY KEY REFERENCES people,
  secret_sealed TEXT NOT NULL,
  last_step INTEGER NOT NULL,               -- a code works once
  confirmed_at INTEGER,
  next_sealed TEXT   -- a new app that waits for its first code; the old one counts until then
) STRICT;

-- For someone whose phone is lost. Each works once.
CREATE TABLE recovery_codes (
  person_id TEXT NOT NULL REFERENCES people,
  code_hash TEXT NOT NULL,
  used_at INTEGER,
  PRIMARY KEY (person_id, code_hash)
) STRICT, WITHOUT ROWID;

CREATE TABLE auth_sessions (
  auth_session_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  token_hash TEXT NOT NULL UNIQUE,
  client TEXT NOT NULL CHECK (client IN ('web','ios','android','api')),
  strength TEXT NOT NULL CHECK (strength IN (
    'email_code','password','outside','passkey','authenticator','recovery_code')),
  created_at INTEGER NOT NULL,
  strong_until INTEGER,
  last_seen_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;
CREATE INDEX auth_sessions_person ON auth_sessions (person_id);

-- A computer at the front desk that the studio trusts. Together with someone's PIN it opens the work
-- there. The secret is in a cookie of that browser.
CREATE TABLE desk_computers (
  desk_computer_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  name TEXT NOT NULL,
  secret_hash TEXT NOT NULL UNIQUE,
  lock_minutes INTEGER NOT NULL CHECK (lock_minutes BETWEEN 5 AND 60),
  added_by TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  used_at INTEGER NOT NULL,                 -- when someone last came in there
  wrong_since INTEGER NOT NULL DEFAULT 0,   -- the hour in which wrong PINs are counted
  wrong_tries INTEGER NOT NULL DEFAULT 0,
  shut_at INTEGER,                          -- after too many; a manager opens it again
  ended_at INTEGER
) STRICT;

CREATE TABLE desk_pins (
  person_id TEXT PRIMARY KEY REFERENCES people,
  pin_hash TEXT NOT NULL,
  set_at INTEGER NOT NULL,
  wrong_tries INTEGER NOT NULL DEFAULT 0,   -- in a row
  waits_until INTEGER
) STRICT;

-- Someone at such a computer, until they or an idle quarter of an hour lock it. It has ids like a
-- sign-in and ends with the others, but stands apart, so that nothing takes a PIN for more than it is.
CREATE TABLE desk_turns (
  auth_session_id TEXT PRIMARY KEY,
  desk_computer_id TEXT NOT NULL REFERENCES desk_computers,
  person_id TEXT NOT NULL REFERENCES people,
  token_hash TEXT NOT NULL UNIQUE,
  by_pin INTEGER NOT NULL CHECK (by_pin IN (0, 1)),  -- 0: signed in there in the usual way
  proof TEXT NOT NULL,                      -- the last one they showed
  started_at INTEGER NOT NULL,
  used_at INTEGER NOT NULL,                 -- the last touch
  full_until INTEGER NOT NULL,              -- after it, a PIN opens only the work at the desk
  strong_until INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  ended_at INTEGER
) STRICT;
CREATE INDEX desk_turns_person ON desk_turns (person_id);
CREATE INDEX desk_turns_computer ON desk_turns (desk_computer_id);

CREATE TABLE devices (
  device_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  platform TEXT NOT NULL CHECK (platform IN ('ios','android','web')),
  push_address_sealed TEXT NOT NULL,        -- Sealed: the relay's handle, or a push token in a branded app
  push_address_hash TEXT NOT NULL UNIQUE,
  locale TEXT NOT NULL,
  seen_at INTEGER NOT NULL,
  dead_at INTEGER
) STRICT;

---------------------------------------------------------------- client record: tags, notes, forms
CREATE TABLE tags (
  tag_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  color TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('person','content')),
  rule_json TEXT,                           -- SegmentRule: the tag is kept by a rule, not by hand
  archived_at INTEGER
) STRICT;
CREATE UNIQUE INDEX tags_name ON tags (kind, name COLLATE NOCASE) WHERE archived_at IS NULL;

CREATE TABLE person_tags (
  person_id TEXT NOT NULL REFERENCES people,
  tag_id TEXT NOT NULL REFERENCES tags,
  source TEXT NOT NULL CHECK (source IN ('staff','rule','import')),
  added_by TEXT REFERENCES people,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (person_id, tag_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX person_tags_tag ON person_tags (tag_id);

CREATE TABLE notes (
  note_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT REFERENCES studios,
  session_id TEXT REFERENCES sessions,
  audience TEXT NOT NULL CHECK (audience IN ('all_staff','managers','instructors')),
  sensitive INTEGER NOT NULL CHECK (sensitive IN (0,1)),
  body TEXT NOT NULL,
  author_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  kind TEXT NOT NULL DEFAULT 'note' CHECK (kind IN ('note','goal')),
  file_id TEXT REFERENCES files,
  pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0,1)),
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX notes_person ON notes (person_id, created_at);

CREATE TABLE forms (
  form_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('waiver','intake')),
  name TEXT NOT NULL,                       -- what staff call it
  for_everything INTEGER NOT NULL CHECK (for_everything IN (0,1)), -- if not, see service_forms
  edition INTEGER,                          -- the one that is asked for; empty until it is published
  counts_from INTEGER,                      -- answers to an edition before this one count no longer
  version INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;

-- What people signed stays as they saw it: an edition never changes after it is published.
CREATE TABLE form_editions (
  form_id TEXT NOT NULL REFERENCES forms,
  edition INTEGER NOT NULL,
  body_json TEXT NOT NULL,                  -- FormBody, by locale
  valid_days INTEGER CHECK (valid_days > 0),
  published_at INTEGER,
  PRIMARY KEY (form_id, edition)
) STRICT, WITHOUT ROWID;

CREATE TABLE form_answers (
  form_answer_id TEXT PRIMARY KEY,
  form_id TEXT NOT NULL,
  edition INTEGER NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  signed_by TEXT REFERENCES people,         -- the guardian, for a child; empty if it was on paper
  noted_by TEXT REFERENCES people,          -- who saw the paper
  answers_sealed TEXT,                      -- Answers; empty on paper, and once they are forgotten
  signed_name TEXT,
  signed_at INTEGER NOT NULL,
  expires_at INTEGER,
  document_file_id TEXT REFERENCES files,
  FOREIGN KEY (form_id, edition) REFERENCES form_editions (form_id, edition)
) STRICT;
CREATE INDEX form_answers_person ON form_answers (person_id, form_id);
CREATE INDEX form_answers_signer ON form_answers (signed_by) WHERE signed_by IS NOT NULL;
CREATE INDEX form_answers_old ON form_answers (signed_at) WHERE answers_sealed IS NOT NULL;

CREATE TABLE files (
  file_id TEXT PRIMARY KEY,
  r2_key TEXT NOT NULL UNIQUE,
  purpose TEXT NOT NULL CHECK (purpose IN ('image','video_master','document','import','export')),
  media_type TEXT NOT NULL,
  bytes INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('public','signed','staff')),
  person_id TEXT REFERENCES people,         -- set when the file is about one person
  created_at INTEGER NOT NULL,
  delete_on TEXT
) STRICT;

---------------------------------------------------------------- what the studio offers
CREATE TABLE services (
  service_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('class','course','workshop','appointment','rental')),
  slug TEXT NOT NULL UNIQUE,
  copy_json TEXT NOT NULL,                  -- LocalizedCopy: name, summary, description
  minutes INTEGER NOT NULL CHECK (minutes > 0),
  default_capacity INTEGER NOT NULL CHECK (default_capacity > 0),
  delivery TEXT NOT NULL CHECK (delivery IN ('in_person','online_one_to_one','online_group','hybrid')),
  image_file_id TEXT REFERENCES files,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE service_tags (
  service_id TEXT NOT NULL REFERENCES services,
  tag_id TEXT NOT NULL REFERENCES tags,
  PRIMARY KEY (service_id, tag_id)
) STRICT, WITHOUT ROWID;

-- The pages of a form signed on paper, as the desk scanned them. Their bytes are sealed in the bucket.
CREATE TABLE form_pages (
  form_answer_id TEXT NOT NULL REFERENCES form_answers ON DELETE CASCADE,
  place INTEGER NOT NULL CHECK (place > 0),
  page_file_id TEXT NOT NULL UNIQUE REFERENCES files ON DELETE CASCADE,
  PRIMARY KEY (form_answer_id, place)
) STRICT, WITHOUT ROWID;
CREATE TABLE service_forms (
  service_id TEXT NOT NULL REFERENCES services,
  form_id TEXT NOT NULL REFERENCES forms,
  PRIMARY KEY (service_id, form_id)
) STRICT, WITHOUT ROWID;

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
CREATE INDEX sessions_standing ON sessions (starts_at) WHERE standing_id IS NOT NULL;

-- One run of a course or workshop that is sold and joined as a whole.
CREATE TABLE course_runs (
  course_run_id TEXT PRIMARY KEY,
  service_id TEXT NOT NULL REFERENCES services,
  studio_id TEXT NOT NULL REFERENCES studios,
  capacity INTEGER NOT NULL CHECK (capacity > 0),
  join_until_at INTEGER NOT NULL,
  drop_in_allowed INTEGER NOT NULL CHECK (drop_in_allowed IN (0,1)),
  state TEXT NOT NULL CHECK (state IN ('draft','open','cancelled','finished')),
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX course_runs_studio ON course_runs (studio_id, state);
CREATE INDEX sessions_course ON sessions (course_run_id, starts_at) WHERE course_run_id IS NOT NULL;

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

---------------------------------------------------------------- private sessions (section 18)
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

-- "Every Tuesday at 10 with Ana", until it is ended.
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

CREATE TABLE appointment_requests (
  request_id TEXT PRIMARY KEY,
  appointment_option_id TEXT NOT NULL REFERENCES appointment_options,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  instructor_id TEXT REFERENCES people,     -- whom the client asked for; NULL: anyone
  client_place_id TEXT REFERENCES client_places,
  offered_instructor_id TEXT REFERENCES people,
  offered_room_id TEXT REFERENCES rooms,
  offered_minutes INTEGER,
  times_json TEXT NOT NULL,                 -- list of wished times; it can be empty when the message says it
  message TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('new','offered','agreed','declined','withdrawn')),
  offered_at INTEGER,                       -- the time the studio offers; held in allocations until it expires
  note TEXT NOT NULL,                       -- what the studio wrote with its answer
  session_id TEXT REFERENCES sessions,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,              -- of the request, then of the offer; that it is over is worked out, not stored
  version INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX appointment_requests_one ON appointment_requests (person_id, appointment_option_id, studio_id) WHERE state IN ('new','offered');
CREATE INDEX appointment_requests_open ON appointment_requests (studio_id, created_at) WHERE state IN ('new','offered');
CREATE INDEX appointment_requests_person ON appointment_requests (person_id, created_at);

-- Where a session happens when the instructor travels. Shown only to staff of that session.
CREATE TABLE client_places (
  client_place_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  label TEXT NOT NULL,
  address_sealed TEXT NOT NULL,
  travel_minutes INTEGER NOT NULL CHECK (travel_minutes >= 0), -- each way; added to the instructor's calendar
  archived_at INTEGER
) STRICT;
CREATE INDEX client_places_person ON client_places (person_id);

-- Someone else is looked for to give a class. What is over tells who stood in for whom.
CREATE TABLE substitution_requests (
  substitution_id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions,
  instructor_id TEXT REFERENCES people,     -- who cannot give it; NULL: nobody was planned
  asked_by TEXT NOT NULL REFERENCES people,
  taken_by TEXT REFERENCES people,          -- whoever said yes first, or got it from a manager
  state TEXT NOT NULL CHECK (state IN ('open','waiting','found','over')),
  note TEXT NOT NULL,                       -- everyone who is asked can read it
  starts_at INTEGER NOT NULL,               -- the time they were asked for; for another one they are asked again
  warn_at INTEGER NOT NULL,                 -- when managers hear that nobody has said yes
  warned_at INTEGER,
  asked_at INTEGER NOT NULL,
  settled_at INTEGER,
  version INTEGER NOT NULL,
  CHECK ((state IN ('waiting','found')) = (taken_by IS NOT NULL)),
  CHECK ((state IN ('found','over')) = (settled_at IS NOT NULL))
) STRICT;
CREATE UNIQUE INDEX substitution_requests_one ON substitution_requests (session_id) WHERE state IN ('open','waiting');
CREATE INDEX substitution_requests_session ON substitution_requests (session_id);

-- Who said no, or was not accepted by a manager.
CREATE TABLE substitution_noes (
  substitution_id TEXT NOT NULL REFERENCES substitution_requests,
  person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL,
  PRIMARY KEY (substitution_id, person_id)
) STRICT, WITHOUT ROWID;

-- Who can give a class. A service without a row can be given by every instructor.
CREATE TABLE service_teachers (
  service_id TEXT NOT NULL REFERENCES services,
  person_id TEXT NOT NULL REFERENCES people,
  PRIMARY KEY (service_id, person_id)
) STRICT, WITHOUT ROWID;

---------------------------------------------------------------- bookings
CREATE TABLE bookings (
  booking_id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions,
  person_id TEXT NOT NULL REFERENCES people,
  booked_by TEXT REFERENCES people,
  course_enrolment_id TEXT REFERENCES course_enrolments,
  attendance_mode TEXT NOT NULL CHECK (attendance_mode IN ('in_person','online')),
  state TEXT NOT NULL CHECK (state IN ('held','waitlisted','offered','booked','cancelled','late_cancelled','attended','no_show')),
  source TEXT NOT NULL CHECK (source IN ('client','staff','import','partner')),
  hold_expires_at INTEGER,
  waitlist_order INTEGER,
  spot TEXT,
  cancelled_at INTEGER,
  checked_in_at INTEGER,
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  CHECK ((state IN ('held','offered')) = (hold_expires_at IS NOT NULL)),
  CHECK (state <> 'waitlisted' OR waitlist_order IS NOT NULL)
) STRICT;
CREATE UNIQUE INDEX booking_once ON bookings (session_id, person_id)
  WHERE state IN ('held','waitlisted','offered','booked','attended','no_show');
CREATE INDEX bookings_person ON bookings (person_id, created_at);
CREATE INDEX bookings_session ON bookings (session_id, state);
CREATE INDEX bookings_by ON bookings (booked_by, created_at) WHERE booked_by IS NOT NULL;
CREATE INDEX bookings_waiting ON bookings (session_id) WHERE state = 'waitlisted';
CREATE INDEX bookings_holds ON bookings (hold_expires_at) WHERE hold_expires_at IS NOT NULL;

-- Who checked in by themselves, with their phone at the desk. It counts while it is of the same moment as
-- checked_in_at of the booking: once staff took it back, a later check-in is theirs.
CREATE TABLE own_check_ins (
  booking_id TEXT PRIMARY KEY REFERENCES bookings,
  at INTEGER NOT NULL
) STRICT;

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

CREATE TABLE course_enrolments (
  course_enrolment_id TEXT PRIMARY KEY,
  course_run_id TEXT NOT NULL REFERENCES course_runs,
  person_id TEXT NOT NULL REFERENCES people,
  order_line_id TEXT REFERENCES order_lines,
  state TEXT NOT NULL CHECK (state IN ('held','enrolled','cancelled')),
  hold_expires_at INTEGER,
  created_at INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX enrolment_once ON course_enrolments (course_run_id, person_id) WHERE state <> 'cancelled';

CREATE TABLE room_rentals (
  rental_id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES rooms,
  renter_id TEXT NOT NULL REFERENCES people,
  purpose TEXT NOT NULL,
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('requested','held','confirmed','cancelled','finished')),
  order_id TEXT REFERENCES orders,
  created_at INTEGER NOT NULL
) STRICT;

---------------------------------------------------------------- products, passes, memberships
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

-- Prices end by date; nothing is edited in place, so an old order still explains itself.
CREATE TABLE prices (
  price_id TEXT PRIMARY KEY,
  product_id TEXT NOT NULL REFERENCES products,
  amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
  from_at INTEGER NOT NULL,
  until_at INTEGER,
  audience TEXT NOT NULL CHECK (audience IN ('everyone','new_clients','tagged')),
  audience_tag_id TEXT REFERENCES tags,
  label TEXT
) STRICT;
CREATE INDEX prices_product ON prices (product_id, from_at);

-- What a pass may be used for. A row is one allowed combination; NULL means any.
CREATE TABLE product_coverage (
  product_id TEXT NOT NULL REFERENCES products,
  line INTEGER NOT NULL,
  service_id TEXT REFERENCES services,
  service_tag_id TEXT REFERENCES tags,
  appointment_option_id TEXT REFERENCES appointment_options, -- only this option of the service
  studio_id TEXT REFERENCES studios,
  includes_video INTEGER NOT NULL DEFAULT 0 CHECK (includes_video IN (0,1)),
  PRIMARY KEY (product_id, line)
) STRICT, WITHOUT ROWID;

-- Append-only. In stock = the sum.
CREATE TABLE stock_moves (
  move_id TEXT PRIMARY KEY,
  product_id TEXT NOT NULL REFERENCES products,
  location_id TEXT NOT NULL REFERENCES locations,
  quantity INTEGER NOT NULL CHECK (quantity <> 0),
  reason TEXT NOT NULL CHECK (reason IN ('received','sold','returned','counted','lost','moved')),
  order_line_id TEXT REFERENCES order_lines,
  actor_id TEXT REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX stock_product ON stock_moves (product_id, location_id);

-- A code that a client says or types to pay less.
CREATE TABLE discounts (
  discount_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  code TEXT NOT NULL COLLATE NOCASE,
  kind TEXT NOT NULL CHECK (kind IN ('percent','amount')),
  value INTEGER NOT NULL CHECK (value > 0), -- bps or cents
  from_at INTEGER NOT NULL,
  until_at INTEGER,
  max_uses INTEGER CHECK (max_uses > 0),
  per_person INTEGER CHECK (per_person > 0),
  version INTEGER NOT NULL,
  UNIQUE (merchant_id, code)
) STRICT;

CREATE TABLE memberships (
  membership_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  payer_id TEXT NOT NULL REFERENCES people,
  product_id TEXT NOT NULL REFERENCES products,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios, -- where they joined; its income
  state TEXT NOT NULL CHECK (state IN ('pending','active','frozen','past_due','ending','ended')),
  terms_json TEXT NOT NULL,                 -- Agreement: the terms and the price of that day
  payment_method_id TEXT REFERENCES payment_methods,
  anchor_day INTEGER NOT NULL CHECK (anchor_day BETWEEN 1 AND 31),
  started_on TEXT NOT NULL,
  next_bill_on TEXT NOT NULL,               -- the first day that no period covers
  committed_until_on TEXT,
  not_before_on TEXT,                       -- imported: never billed for a period that starts before this day
  end_on TEXT,
  billing_hold TEXT CHECK (billing_hold IN ('no_payment_method','staff')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;
-- What reports read by day.
CREATE INDEX memberships_began ON memberships (studio_id, started_on);
CREATE INDEX memberships_over ON memberships (studio_id, end_on) WHERE end_on IS NOT NULL;
CREATE INDEX memberships_person ON memberships (person_id);
CREATE INDEX memberships_payer ON memberships (payer_id);
CREATE INDEX memberships_product ON memberships (product_id, person_id);
CREATE INDEX memberships_due ON memberships (merchant_id, next_bill_on) WHERE state IN ('active','ending');
CREATE INDEX memberships_end ON memberships (merchant_id, end_on) WHERE state = 'ending';

-- The days a member takes a break. A freeze can be planned, and ends early when until_on is set back.
CREATE TABLE membership_freezes (
  membership_id TEXT NOT NULL REFERENCES memberships,
  from_on TEXT NOT NULL,
  until_on TEXT NOT NULL,                   -- exclusive
  state TEXT NOT NULL CHECK (state IN ('planned','running','over')),
  PRIMARY KEY (membership_id, from_on),
  CHECK (from_on < until_on)
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX one_freeze ON membership_freezes (membership_id) WHERE state <> 'over';
CREATE INDEX freezes_begin ON membership_freezes (from_on) WHERE state = 'planned';
CREATE INDEX freezes_end ON membership_freezes (until_on) WHERE state = 'running';

-- One row per membership per period. The unique key is what makes double billing impossible.
CREATE TABLE billing_periods (
  membership_id TEXT NOT NULL REFERENCES memberships,
  period_from_on TEXT NOT NULL,
  period_until_on TEXT NOT NULL,            -- exclusive
  number INTEGER NOT NULL,                  -- its passes are found by it; days made up after a freeze are 0
  amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0), -- without tax; earned day by day
  earned_cents INTEGER NOT NULL DEFAULT 0 CHECK (earned_cents >= 0),
  earned_until_on TEXT,                     -- the days before this one are in the books
  order_line_id TEXT UNIQUE REFERENCES order_lines, -- one sale can begin several memberships
  state TEXT NOT NULL CHECK (state IN ('due','paid','retrying','waived','uncollected')),
  attempt INTEGER NOT NULL DEFAULT 0,
  next_try_at INTEGER,                      -- when it is tried again, or when waiting for the money ends
  PRIMARY KEY (membership_id, period_from_on),
  CHECK (period_from_on < period_until_on)
) STRICT, WITHOUT ROWID;
CREATE INDEX billing_retry ON billing_periods (next_try_at) WHERE state IN ('due','retrying');
CREATE INDEX billing_unearned ON billing_periods (earned_until_on) WHERE earned_cents < amount_cents;

CREATE TRIGGER billing_no_overlap BEFORE INSERT ON billing_periods
WHEN EXISTS (SELECT 1 FROM billing_periods b WHERE b.membership_id = NEW.membership_id
             AND b.period_from_on < NEW.period_until_on AND NEW.period_from_on < b.period_until_on)
BEGIN SELECT raise(ABORT, 'billing periods overlap'); END;
CREATE TRIGGER billing_days_fixed BEFORE UPDATE ON billing_periods
WHEN OLD.membership_id IS NOT NEW.membership_id OR OLD.period_from_on IS NOT NEW.period_from_on OR OLD.period_until_on IS NOT NEW.period_until_on
BEGIN SELECT raise(ABORT, 'the days of a billing period never change'); END;

-- The right to attend. A pack gives one; a membership gives one for each period.
CREATE TABLE entitlements (
  entitlement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  product_id TEXT NOT NULL REFERENCES products,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  source TEXT NOT NULL CHECK (source IN ('order','membership','gift','import','courtesy')),
  source_id TEXT,                           -- order line and unit, membership and period, or outside id
  uses_granted INTEGER CHECK (uses_granted >= 0), -- NULL: unlimited
  value_cents INTEGER NOT NULL,             -- net of tax; spread over its uses as revenue is earned
  starts_on TEXT,                           -- NULL until first use, when the product starts on first use
  expires_on TEXT,
  state TEXT NOT NULL CHECK (state IN ('active','paused','expired','void')),
  created_at INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX entitlement_once ON entitlements (source, source_id) WHERE source_id IS NOT NULL;
CREATE INDEX entitlements_product ON entitlements (product_id);
CREATE INDEX entitlements_person ON entitlements (person_id, state);
CREATE INDEX entitlements_expiry ON entitlements (expires_on) WHERE state = 'active';

-- Append-only, but for what an import wrote. Uses left = uses_granted - sum(uses). A line that is
-- `assumed` and has no booking: a visit that the old system has yet to take (section 8).
CREATE TABLE entitlement_uses (
  use_id TEXT PRIMARY KEY,
  entitlement_id TEXT NOT NULL REFERENCES entitlements,
  booking_id TEXT REFERENCES bookings,
  uses INTEGER NOT NULL CHECK (uses <> 0),  -- negative gives a use back
  reason TEXT NOT NULL CHECK (reason IN ('booking','returned','late_cancel_kept','no_show_kept','adjustment')),
  assumed INTEGER NOT NULL DEFAULT 0 CHECK (assumed IN (0,1)), -- imported: we chose the pass, the source did not say
  value_cents INTEGER NOT NULL,
  actor_id TEXT REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX uses_entitlement ON entitlement_uses (entitlement_id);
CREATE INDEX uses_booking ON entitlement_uses (booking_id);

---------------------------------------------------------------- orders and payments
CREATE TABLE orders (
  order_id TEXT PRIMARY KEY,
  number INTEGER NOT NULL UNIQUE,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios,
  buyer_id TEXT REFERENCES people,          -- NULL: an anonymous sale at the desk
  sold_by TEXT REFERENCES people,
  channel TEXT NOT NULL CHECK (channel IN ('web','ios','android','desk','billing','import')),
  state TEXT NOT NULL CHECK (state IN ('open','awaiting_payment','paid','part_refunded','refunded','void')),
  currency TEXT NOT NULL,
  subtotal_cents INTEGER NOT NULL,
  discount_cents INTEGER NOT NULL,
  tax_cents INTEGER NOT NULL,
  tip_cents INTEGER NOT NULL,
  total_cents INTEGER NOT NULL,
  expires_at INTEGER,
  pay_by_on TEXT,                           -- an invoice: the client owes it, and gets a link to pay
  created_at INTEGER NOT NULL,
  paid_at INTEGER,
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX orders_buyer ON orders (buyer_id, created_at);
CREATE INDEX orders_paid ON orders (merchant_id, paid_at);

CREATE TABLE order_lines (
  order_line_id TEXT PRIMARY KEY,
  order_id TEXT NOT NULL REFERENCES orders,
  product_id TEXT NOT NULL REFERENCES products,
  price_id TEXT REFERENCES prices,
  for_person_id TEXT REFERENCES people,
  quantity INTEGER NOT NULL CHECK (quantity > 0),
  unit_cents INTEGER NOT NULL,
  discount_cents INTEGER NOT NULL,
  tax_cents INTEGER NOT NULL,
  total_cents INTEGER NOT NULL,
  fulfil_json TEXT NOT NULL,                -- Fulfilment: what paying gives (a booking, a course place, a gift)
  fulfilled_at INTEGER
) STRICT;
CREATE INDEX order_lines_product ON order_lines (product_id);
CREATE INDEX order_lines_order ON order_lines (order_id);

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

-- A pass that nobody can use for a while. It then lasts longer by these days.
CREATE TABLE entitlement_freezes (
  entitlement_id TEXT NOT NULL REFERENCES entitlements,
  from_on TEXT NOT NULL,
  until_on TEXT,                            -- NULL while it lasts
  PRIMARY KEY (entitlement_id, from_on)
) STRICT, WITHOUT ROWID;

-- Every order that belongs to a booking: the deposit, the rest, a late fee.
CREATE TABLE booking_orders (
  booking_id TEXT NOT NULL REFERENCES bookings,
  order_id TEXT NOT NULL REFERENCES orders,
  part TEXT NOT NULL CHECK (part IN ('whole','deposit','rest','fee')),
  PRIMARY KEY (booking_id, order_id)
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX booking_order_once ON booking_orders (booking_id, part) WHERE part <> 'fee';
CREATE INDEX booking_orders_order ON booking_orders (order_id);

-- What a client said yes to beside the button: their saved card is charged at most this by itself.
CREATE TABLE fee_agreements (
  booking_id TEXT PRIMARY KEY REFERENCES bookings,
  person_id TEXT NOT NULL REFERENCES people,  -- who said yes. Only their own card is charged
  late_cancel_cents INTEGER CHECK (late_cancel_cents > 0),
  no_show_cents INTEGER CHECK (no_show_cents > 0),
  agreed_at INTEGER NOT NULL
) STRICT;

-- Fees that wait until the visit is settled. Until then staff can let them pass. Then an order takes
-- the place of the row.
CREATE TABLE fees_due (
  booking_id TEXT PRIMARY KEY REFERENCES bookings,
  reason TEXT NOT NULL CHECK (reason IN ('late_cancel','no_show')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0), -- before tax that is added
  due_at INTEGER NOT NULL
) STRICT;
CREATE INDEX fees_due_at ON fees_due (due_at);

-- What a fee is on a bill. Made with the rule, so that the studio can set its tax and its name.
CREATE TABLE fee_products (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  reason TEXT NOT NULL CHECK (reason IN ('late_cancel','no_show')),
  product_id TEXT NOT NULL REFERENCES products,
  PRIMARY KEY (merchant_id, reason)
) STRICT, WITHOUT ROWID;

-- Orders that a code made cheaper. One that nobody paid is void, and does not count.
CREATE TABLE discount_uses (
  discount_id TEXT NOT NULL REFERENCES discounts,
  order_id TEXT NOT NULL REFERENCES orders,
  person_id TEXT REFERENCES people,
  amount_cents INTEGER NOT NULL,
  PRIMARY KEY (discount_id, order_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX discount_uses_order ON discount_uses (order_id);

-- The payment provider's customer for a person, at one merchant.
CREATE TABLE payment_customers (
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_customer TEXT NOT NULL,
  read_at INTEGER,                          -- when it said which cards there are; empty: ask again
  PRIMARY KEY (person_id, merchant_id),
  UNIQUE (merchant_id, provider_customer)
) STRICT, WITHOUT ROWID;

CREATE TABLE payment_methods (
  payment_method_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_ref TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('card','bank')),
  brand TEXT NOT NULL,
  last4 TEXT NOT NULL,
  expires TEXT,                             -- YYYY-MM
  is_default INTEGER NOT NULL CHECK (is_default IN (0,1)),
  state TEXT NOT NULL CHECK (state IN ('usable','expired','removed')),
  UNIQUE (merchant_id, provider_ref)
) STRICT;
CREATE INDEX payment_methods_person ON payment_methods (person_id);
-- The one that memberships are charged to.
CREATE UNIQUE INDEX one_default_method ON payment_methods (person_id, merchant_id)
  WHERE is_default = 1 AND state = 'usable';

CREATE TABLE payments (
  payment_id TEXT PRIMARY KEY,
  order_id TEXT NOT NULL REFERENCES orders,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  tender TEXT NOT NULL CHECK (tender IN ('card','bank','cash','check','gift_card','credit','external')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  fee_cents INTEGER,                        -- the provider's; NULL until it tells us
  platform_fee_base_cents INTEGER NOT NULL CHECK (platform_fee_base_cents BETWEEN 0 AND amount_cents), -- without tax and tips
  platform_fee_cents INTEGER,               -- Openmind Cloud's share, as read from the provider; 0 when self-hosted
  state TEXT NOT NULL CHECK (state IN ('starting','needs_client','processing','cancelling','succeeded','failed','cancelled','uncertain')),
  provider_ref TEXT,
  attempt INTEGER NOT NULL CHECK (attempt > 0),
  idempotency_key TEXT NOT NULL UNIQUE,     -- always made from payment_id: one try, one key
  failure TEXT,                             -- PaymentFailure code, closed set
  payout_id TEXT REFERENCES payouts,
  created_at INTEGER NOT NULL,
  settled_at INTEGER
) STRICT;
CREATE UNIQUE INDEX payments_provider ON payments (merchant_id, provider_ref) WHERE provider_ref IS NOT NULL;
CREATE INDEX payments_order ON payments (order_id);
-- A new try cannot start while an earlier one could still take money.
CREATE UNIQUE INDEX one_open_payment ON payments (order_id)
  WHERE state IN ('starting','needs_client','processing','cancelling','uncertain');
-- An order is paid by card or bank at most once. Two cards for one order are two orders.
CREATE UNIQUE INDEX one_provider_payment ON payments (order_id)
  WHERE tender IN ('card','bank') AND state IN ('starting','needs_client','processing','cancelling','uncertain','succeeded');

-- A try to charge a saved card while the person was not there. Any other payment by card is made in
-- a form, or in the payment box of a site (box_payments).
CREATE TABLE saved_card_payments (
  payment_id TEXT PRIMARY KEY REFERENCES payments,
  payment_method_id TEXT NOT NULL REFERENCES payment_methods
) STRICT, WITHOUT ROWID;

-- The card readers that stand on the counters. They are set up at Stripe first.
CREATE TABLE card_readers (
  reader_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants, -- whose account at Stripe it belongs to
  studio_id TEXT NOT NULL REFERENCES studios,     -- where it stands
  provider_ref TEXT NOT NULL,
  name TEXT NOT NULL,                             -- as at Stripe when it was placed here
  placed_at INTEGER NOT NULL,
  removed_at INTEGER
) STRICT;
CREATE UNIQUE INDEX one_reader ON card_readers (merchant_id, provider_ref) WHERE removed_at IS NULL;

-- The payments that ask for a card on a reader.
CREATE TABLE reader_payments (
  payment_id TEXT PRIMARY KEY REFERENCES payments,
  reader_id TEXT NOT NULL REFERENCES card_readers
) STRICT, WITHOUT ROWID;
CREATE INDEX reader_payments_reader ON reader_payments (reader_id);

CREATE TABLE refunds (
  refund_id TEXT PRIMARY KEY,
  payment_id TEXT NOT NULL REFERENCES payments,
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  destination TEXT NOT NULL CHECK (destination IN ('original','credit','cash')),
  platform_fee_returned_cents INTEGER,      -- as read from the provider
  made_at_provider INTEGER NOT NULL DEFAULT 0 CHECK (made_at_provider IN (0,1)), -- started in the studio's Stripe dashboard
  state TEXT NOT NULL CHECK (state IN ('starting','processing','succeeded','failed','uncertain')),
  reason TEXT NOT NULL,
  provider_ref TEXT,
  idempotency_key TEXT NOT NULL UNIQUE,
  by_person_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TRIGGER refund_not_more BEFORE INSERT ON refunds
WHEN NEW.amount_cents + (SELECT coalesce(sum(amount_cents), 0) FROM refunds WHERE payment_id = NEW.payment_id AND state <> 'failed')
     > (SELECT amount_cents FROM payments WHERE payment_id = NEW.payment_id)
BEGIN SELECT raise(ABORT, 'refund is more than the payment'); END;
CREATE TRIGGER refund_not_more_later BEFORE UPDATE ON refunds
WHEN NEW.state <> 'failed'
 AND NEW.amount_cents + (SELECT coalesce(sum(amount_cents), 0) FROM refunds
                         WHERE payment_id = NEW.payment_id AND state <> 'failed' AND refund_id <> OLD.refund_id)
     > (SELECT amount_cents FROM payments WHERE payment_id = NEW.payment_id)
BEGIN SELECT raise(ABORT, 'refund is more than the payment'); END;
CREATE TRIGGER refund_of_paid BEFORE INSERT ON refunds
WHEN (SELECT state <> 'succeeded' AND coalesce(failure, '') <> 'sent_back' FROM payments
      WHERE payment_id = NEW.payment_id)
BEGIN SELECT raise(ABORT, 'only money that came can be refunded'); END;

-- What each refund took, so that the next one of the same line takes only what is left. Without a
-- line it is the tip that went back. Money that came for nothing has no row here.
CREATE TABLE refund_parts (
  refund_id TEXT PRIMARY KEY REFERENCES refunds,
  order_line_id TEXT REFERENCES order_lines,
  tax_cents INTEGER NOT NULL CHECK (tax_cents >= 0),
  unearned_cents INTEGER NOT NULL CHECK (unearned_cents >= 0), -- from what the client had still to get
  earned_cents INTEGER NOT NULL CHECK (earned_cents >= 0)
) STRICT;
CREATE INDEX refund_parts_line ON refund_parts (order_line_id);
CREATE INDEX refunds_payment ON refunds (payment_id);
-- Few refunds are open at a time, so this stays small.
CREATE INDEX refunds_open ON refunds (payment_id) WHERE state IN ('starting','processing','uncertain');
-- Money that came for nothing, for the list of what has to go back.
CREATE INDEX payments_sent_back ON payments (order_id) WHERE failure = 'sent_back';

-- The desk gives up what nobody paid, lists its sales, and finds what a client got.
CREATE INDEX orders_owed ON orders (studio_id, created_at) WHERE state = 'awaiting_payment';
CREATE INDEX orders_waiting ON orders (expires_at) WHERE state = 'open';
CREATE INDEX orders_studio ON orders (studio_id, number) WHERE paid_at IS NOT NULL;
CREATE INDEX order_lines_person ON order_lines (for_person_id);
-- What reports read of the sales.
CREATE INDEX orders_sold ON orders (studio_id, paid_at) WHERE paid_at IS NOT NULL;
CREATE INDEX refunds_made ON refunds (created_at);

CREATE TABLE payouts (
  payout_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_ref TEXT NOT NULL,
  amount_cents INTEGER NOT NULL,
  arrives_on TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('on_the_way','arrived','failed')),
  UNIQUE (merchant_id, provider_ref)
) STRICT;

-- Every line of the balance that Stripe keeps for a merchant, once. What of it the books have is in
-- `books_cents`, and the rest is of sales that were not made here.
CREATE TABLE balance_lines (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_ref TEXT NOT NULL,
  at INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('payment','refund','unused','paid_back_there','dispute','provider_fee','payout','elsewhere','unknown')),
  provider_word TEXT,                       -- of an unknown kind, SafeCode
  currency TEXT NOT NULL,                   -- a line in another one than the merchant's has no shares
  amount_cents INTEGER NOT NULL,            -- before the fees; what left the balance is below zero
  processing_fee_cents INTEGER NOT NULL,
  platform_fee_cents INTEGER NOT NULL,      -- Openmind Cloud's share
  books_cents INTEGER NOT NULL,             -- after the fees
  elsewhere_cents INTEGER NOT NULL,
  payment_id TEXT REFERENCES payments,
  payout_id TEXT REFERENCES payouts,
  PRIMARY KEY (merchant_id, provider_ref)
) STRICT, WITHOUT ROWID;
CREATE INDEX balance_lines_look ON balance_lines (merchant_id, at)
  WHERE kind IN ('paid_back_there','dispute','unknown');
CREATE INDEX balance_lines_payout ON balance_lines (payout_id) WHERE payout_id IS NOT NULL;

-- How far the balance of an account has been read, and what was in it then.
CREATE TABLE balance_reads (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  read_from INTEGER NOT NULL,               -- what came before is not looked at
  read_until INTEGER NOT NULL,
  books_cents INTEGER NOT NULL,
  elsewhere_cents INTEGER NOT NULL
) STRICT;

CREATE INDEX payouts_day ON payouts (merchant_id, arrives_on);

-- A gift card is turned into the credit of a client once, as a whole.
CREATE TABLE gift_cards (
  gift_card_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  order_line_id TEXT REFERENCES order_lines,  -- NULL for one that was imported
  code_hash TEXT NOT NULL UNIQUE,             -- to find it
  code_sealed TEXT NOT NULL,                  -- to show it to the buyer and to staff again
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  last_day TEXT,
  state TEXT NOT NULL CHECK (state IN ('active','used','void','expired')),
  used_by_person_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  closed_at INTEGER
) STRICT;
CREATE INDEX gift_cards_line ON gift_cards (order_line_id);
CREATE INDEX gift_cards_last_day ON gift_cards (merchant_id, last_day) WHERE state = 'active';

-- What a merchant owes a client, to spend there. Append-only; the credit is the sum.
CREATE TABLE credit_moves (
  move_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  person_id TEXT NOT NULL REFERENCES people,
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0),
  reason TEXT NOT NULL CHECK (reason IN ('spent','refund','given','gift_card','import','referral')),
  payment_id TEXT REFERENCES payments,        -- of what it was spent on, or came back from
  note TEXT,
  by_person_id TEXT REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX credit_moves_person ON credit_moves (person_id, merchant_id);
CREATE TRIGGER credit_not_below_zero BEFORE INSERT ON credit_moves
WHEN NEW.amount_cents + (SELECT coalesce(sum(amount_cents), 0) FROM credit_moves
                         WHERE person_id = NEW.person_id AND merchant_id = NEW.merchant_id) < 0
BEGIN SELECT raise(ABORT, 'more than the credit'); END;

---------------------------------------------------------------- books
-- Double entry, append-only. A mistake is fixed by a reversing entry.
CREATE TABLE journal_entries (
  entry_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT REFERENCES studios,
  on_day TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('sale','payment','fee','refund','dispute','payout','revenue_earned','breakage','gift_issued','credit_change','instructor_pay','expense','opening_balance','reversal','adjustment')),
  source_kind TEXT NOT NULL,
  source_id TEXT NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1,      -- 2 and up: posted again after a reversal
  reverses TEXT UNIQUE REFERENCES journal_entries,
  created_at INTEGER NOT NULL,
  UNIQUE (kind, source_kind, source_id, revision)
) STRICT;
CREATE INDEX journal_day ON journal_entries (merchant_id, on_day);

CREATE TABLE journal_lines (
  entry_id TEXT NOT NULL REFERENCES journal_entries,
  line INTEGER NOT NULL,
  account TEXT NOT NULL CHECK (account IN ('cash_on_hand','provider_clearing','bank','receivable','deferred_revenue','gift_card_liability','client_credit','tax_payable','tips_payable','instructor_payable','due_between_studios','revenue_classes','revenue_courses','revenue_memberships','revenue_retail','revenue_rental','revenue_video','revenue_fees','breakage_income','processing_fees','platform_fees','instructor_cost','other_expense','dispute_loss','opening_equity')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0), -- debit positive, credit negative; an entry sums to 0
  other_merchant_id TEXT REFERENCES merchants, -- who the other side is, for due_between_studios
  PRIMARY KEY (entry_id, line),
  CHECK ((account = 'due_between_studios') = (other_merchant_id IS NOT NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX journal_account ON journal_lines (account, entry_id);

CREATE TRIGGER journal_entries_fixed BEFORE UPDATE ON journal_entries BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_entries_kept BEFORE DELETE ON journal_entries BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
-- INSERT OR REPLACE would delete without the trigger above, so an existing id is refused too.
CREATE TRIGGER journal_entries_new BEFORE INSERT ON journal_entries
WHEN EXISTS (SELECT 1 FROM journal_entries e WHERE e.entry_id = NEW.entry_id
             OR (e.kind = NEW.kind AND e.source_kind = NEW.source_kind AND e.source_id = NEW.source_id AND e.revision = NEW.revision))
BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_new BEFORE INSERT ON journal_lines
WHEN EXISTS (SELECT 1 FROM journal_lines l WHERE l.entry_id = NEW.entry_id AND l.line = NEW.line)
BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_fixed BEFORE UPDATE ON journal_lines BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_kept BEFORE DELETE ON journal_lines BEGIN SELECT raise(ABORT, 'journal is append-only'); END;

CREATE TABLE cash_counts (
  cash_count_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios,
  counted_by TEXT NOT NULL REFERENCES people,
  counted_cents INTEGER NOT NULL CHECK (counted_cents >= 0),
  expected_cents INTEGER NOT NULL,          -- cash_on_hand at that moment; a difference is an entry, with a note
  note TEXT,
  at INTEGER NOT NULL
) STRICT;

-- What was taken out of the drawer after it was counted, and brought to the bank.
CREATE TABLE cash_banked (
  cash_count_id TEXT PRIMARY KEY REFERENCES cash_counts,
  banked_cents INTEGER NOT NULL CHECK (banked_cents > 0)
) STRICT;
CREATE INDEX cash_counts_studio ON cash_counts (studio_id, at);

CREATE TABLE book_closings (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  through_on TEXT NOT NULL,
  closed_by TEXT NOT NULL REFERENCES people,
  closed_at INTEGER NOT NULL,
  PRIMARY KEY (merchant_id, through_on)
) STRICT, WITHOUT ROWID;

-- What the last check of the books of a merchant found. Each night they are counted a second time,
-- from orders, passes, billing periods, gift cards and credit.
CREATE TABLE book_checks (
  merchant_id TEXT PRIMARY KEY REFERENCES merchants,
  at INTEGER NOT NULL,
  off_json TEXT NOT NULL                    -- Vec<Mismatch>, [] when all is well
) STRICT;

-- How many days someone has to pay the bill of a private session, for the options that are paid by
-- invoice.
CREATE TABLE appointment_bills (
  appointment_option_id TEXT PRIMARY KEY REFERENCES appointment_options,
  pay_days INTEGER NOT NULL CHECK (pay_days BETWEEN 1 AND 90)
) STRICT, WITHOUT ROWID;

-- What a person wrote down that the books cannot know by themselves, such as rent. Its journal entry
-- says when it counts.
CREATE TABLE expenses (
  expense_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT REFERENCES studios,
  on_day TEXT NOT NULL,                     -- when it was paid; the books have a later day if the month was closed
  kind TEXT NOT NULL CHECK (kind IN ('rent','utilities','supplies','marketing','software','insurance','wages','tax','other','sales_tax','tips')),
  payee TEXT NOT NULL CHECK (payee <> ''),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  paid_from TEXT NOT NULL CHECK (paid_from IN ('bank','drawer')),
  note TEXT,
  added_by TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  removed_by TEXT REFERENCES people,
  removed_at INTEGER,
  CHECK (paid_from = 'bank' OR studio_id IS NOT NULL),
  CHECK ((removed_at IS NULL) = (removed_by IS NULL))
) STRICT;

---------------------------------------------------------------- pay
-- What was agreed with someone who works in a studio. It is never changed: other terms begin on a day.
CREATE TABLE pay_agreements (
  agreement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  service_id TEXT REFERENCES services,      -- NULL: every service
  terms_json TEXT NOT NULL,                 -- PayTerms, a tagged union
  from_on TEXT NOT NULL,
  until_on TEXT,                            -- the last day; the day before from_on: it was taken back
  agreed_by TEXT NOT NULL REFERENCES people,
  agreed_at INTEGER NOT NULL
) STRICT;
CREATE INDEX pay_agreements_person ON pay_agreements (studio_id, person_id);

-- What a person added to what someone is owed, or took off.
CREATE TABLE pay_extras (
  pay_extra_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  on_day TEXT NOT NULL,
  label TEXT NOT NULL CHECK (label <> ''),
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0),
  added_by TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  removed_by TEXT REFERENCES people,
  removed_at INTEGER,
  CHECK ((removed_at IS NULL) = (removed_by IS NULL))
) STRICT;
CREATE INDEX pay_extras_day ON pay_extras (studio_id, on_day) WHERE removed_at IS NULL;

-- A statement that waits, because a person said so. A row that is gone was let go.
CREATE TABLE pay_holds (
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  from_on TEXT NOT NULL,                    -- the first day of the pay period
  because TEXT NOT NULL CHECK (because <> ''),
  held_by TEXT NOT NULL REFERENCES people,
  held_at INTEGER NOT NULL,
  PRIMARY KEY (studio_id, person_id, from_on)
) STRICT, WITHOUT ROWID;

-- What someone is paid for a pay period, as it was released. Until then it is worked out each time,
-- and nothing of it is kept.
CREATE TABLE pay_statements (
  statement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  from_on TEXT NOT NULL,
  until_on TEXT NOT NULL,
  total_cents INTEGER NOT NULL,             -- the sum of its lines
  carried_cents INTEGER NOT NULL CHECK (carried_cents <= 0), -- paid too much before, and still open
  to_pay_cents INTEGER NOT NULL CHECK (to_pay_cents = max(0, total_cents + carried_cents)),
  released_by TEXT NOT NULL REFERENCES people,
  released_at INTEGER NOT NULL,
  paid_on TEXT,
  paid_how TEXT CHECK (paid_how IN ('bank','cash','check','payroll')),
  paid_by TEXT REFERENCES people,           -- who said so
  CHECK (from_on <= until_on),
  CHECK ((paid_on IS NULL) = (paid_how IS NULL) AND (paid_on IS NULL) = (paid_by IS NULL)),
  UNIQUE (studio_id, person_id, from_on, until_on)
) STRICT;
CREATE INDEX pay_statements_person ON pay_statements (person_id, until_on);

CREATE TABLE pay_lines (
  statement_id TEXT NOT NULL REFERENCES pay_statements,
  line INTEGER NOT NULL,
  about_kind TEXT NOT NULL CHECK (about_kind IN ('session','hours','salary','extra')),
  about_id TEXT NOT NULL,                   -- a session, the Monday of a week, or an extra
  label TEXT NOT NULL,
  day TEXT NOT NULL,
  basis_json TEXT NOT NULL,                 -- PayBasis: every number that it was worked out from
  worth_cents INTEGER NOT NULL,
  paid_before_cents INTEGER NOT NULL,       -- by earlier statements, for the same thing
  amount_cents INTEGER NOT NULL CHECK (amount_cents = worth_cents - paid_before_cents),
  PRIMARY KEY (statement_id, line),
  UNIQUE (statement_id, about_kind, about_id)
) STRICT, WITHOUT ROWID;

---------------------------------------------------------------- messages
CREATE TABLE consents (
  person_id TEXT NOT NULL REFERENCES people,
  channel TEXT NOT NULL CHECK (channel IN ('email','sms','push')),
  purpose TEXT NOT NULL CHECK (purpose IN ('service','marketing')),
  state TEXT NOT NULL CHECK (state IN ('granted','refused','unknown')),
  evidence TEXT NOT NULL CHECK (evidence IN ('sign_up','settings','unsubscribe_link','staff','import','provider_complaint')),
  at INTEGER NOT NULL,
  PRIMARY KEY (person_id, channel, purpose)
) STRICT, WITHOUT ROWID;

-- A person's quiet wishes. staff_reason is seen by managers only.
CREATE TABLE message_wishes (
  person_id TEXT NOT NULL REFERENCES people,
  what TEXT NOT NULL CHECK (what IN ('no_we_miss_you','no_marketing_by_staff')),
  staff_reason TEXT,
  set_by TEXT REFERENCES people,
  at INTEGER NOT NULL,
  PRIMARY KEY (person_id, what)
) STRICT, WITHOUT ROWID;

-- Text messages, without the words and without the number they went to.
CREATE TABLE texts (
  effect_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  kind TEXT NOT NULL CHECK (kind IN ('welcome','place_offered','called_off','moved','reminder','substitute_asked')),
  month TEXT NOT NULL,
  parts INTEGER NOT NULL CHECK (parts > 0),
  state TEXT NOT NULL CHECK (state IN ('sending','sent','refused','unknown')),
  outside_id TEXT,
  at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX texts_of_month ON texts (merchant_id, month);
CREATE INDEX texts_of_person ON texts (person_id, at);

-- Addresses that an email service could not reach for good. News and offers are not sent there until
-- a code to sign in with arrived. An address that nobody has any more is forgotten.
CREATE TABLE returned_mail (
  address TEXT PRIMARY KEY,                 -- as in contact_points
  since INTEGER NOT NULL
) STRICT;

CREATE TABLE templates (
  template_id TEXT NOT NULL,
  version INTEGER NOT NULL,
  kind TEXT NOT NULL,                       -- MessageKind, closed set in code
  copy_json TEXT NOT NULL,                  -- TemplateCopy, by locale and channel
  published_at INTEGER,
  PRIMARY KEY (template_id, version)
) STRICT;

-- An email to a group of clients. It speaks for one studio, whose name and address end it.
CREATE TABLE campaigns (
  campaign_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  plan_id TEXT REFERENCES marketing_plans,
  name TEXT NOT NULL,
  audience_json TEXT NOT NULL,              -- Audience
  letters_json TEXT NOT NULL,               -- CampaignLetter by language
  state TEXT NOT NULL CHECK (state IN ('draft','scheduled','sending','sent','cancelled')),
  send_at INTEGER,
  origin TEXT,                              -- where this instance is, for the links in it
  author_id TEXT NOT NULL REFERENCES people,
  approved_by TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  line_after TEXT,                          -- while people are put in line: who was the last so far
  CHECK (state IN ('draft','cancelled') OR (send_at IS NOT NULL AND origin IS NOT NULL AND approved_by IS NOT NULL))
) STRICT;

-- One row for each person who gets it, written when its time comes.
CREATE TABLE campaign_people (
  campaign_id TEXT NOT NULL REFERENCES campaigns,
  person_id TEXT NOT NULL REFERENCES people,
  state TEXT NOT NULL CHECK (state IN ('queued','sending','sent','skipped','failed')),
  first_sent_at INTEGER,                    -- when it was first handed over
  settled_at INTEGER,
  PRIMARY KEY (campaign_id, person_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX campaign_people_open ON campaign_people (campaign_id, state DESC, person_id) WHERE state IN ('queued','sending');
CREATE INDEX campaign_people_person ON campaign_people (person_id);

-- The pictures of an email to a group. The first stands above the words, the others below.
CREATE TABLE campaign_pictures (
  campaign_id TEXT NOT NULL REFERENCES campaigns,
  place INTEGER NOT NULL CHECK (place > 0),
  media_item_id TEXT NOT NULL REFERENCES media_items,
  PRIMARY KEY (campaign_id, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX campaign_pictures_media ON campaign_pictures (media_item_id);

-- Emails that send themselves: what a studio says at each occasion. No row: as it comes, and off.
CREATE TABLE auto_emails (
  studio_id TEXT NOT NULL REFERENCES studios,
  occasion TEXT NOT NULL,                   -- Occasion, closed set in code
  is_on INTEGER NOT NULL CHECK (is_on IN (0,1)),
  number INTEGER NOT NULL CHECK (number > 0), -- days or visits, by occasion
  link TEXT,
  letters_json TEXT NOT NULL,               -- AutoLetter by language
  origin TEXT,                              -- where this instance is, for the links in it
  approved_by TEXT REFERENCES people,
  version INTEGER NOT NULL,
  PRIMARY KEY (studio_id, occasion),
  CHECK (is_on = 0 OR (origin IS NOT NULL AND approved_by IS NOT NULL))
) STRICT, WITHOUT ROWID;

-- One row for each of them that went out to someone, or is about to. One that was no longer true
-- when its time came is deleted.
CREATE TABLE auto_email_people (
  auto_email_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  occasion TEXT NOT NULL,
  entitlement_id TEXT REFERENCES entitlements, -- the pass it is about
  once_key TEXT NOT NULL UNIQUE,            -- the same for the same email, so nobody gets it twice
  state TEXT NOT NULL CHECK (state IN ('queued','sending','sent','failed')),
  on_day TEXT NOT NULL,                     -- when it was planned, at the studio
  first_sent_at INTEGER,                    -- when it was first handed over
  created_at INTEGER NOT NULL,
  settled_at INTEGER
) STRICT;
CREATE INDEX auto_email_people_person ON auto_email_people (person_id);
CREATE INDEX auto_email_people_sent ON auto_email_people (settled_at) WHERE state = 'sent';
CREATE INDEX auto_email_people_failed ON auto_email_people (settled_at) WHERE state = 'failed';

-- What the page behind an email that sends itself gives its reader, as a studio wants it.
CREATE TABLE auto_email_offers (
  studio_id TEXT NOT NULL,
  occasion TEXT NOT NULL,
  product_id TEXT REFERENCES products,      -- a visit or a pack for nothing
  more_days INTEGER CHECK (more_days > 0),  -- by so many days the pass lasts longer
  PRIMARY KEY (studio_id, occasion),
  FOREIGN KEY (studio_id, occasion) REFERENCES auto_emails,
  CHECK ((product_id IS NULL) <> (more_days IS NULL))
) STRICT, WITHOUT ROWID;

-- The same for an email that sends itself.
CREATE TABLE auto_email_pictures (
  studio_id TEXT NOT NULL,
  occasion TEXT NOT NULL,
  place INTEGER NOT NULL CHECK (place > 0),
  media_item_id TEXT NOT NULL REFERENCES media_items,
  PRIMARY KEY (studio_id, occasion, place),
  FOREIGN KEY (studio_id, occasion) REFERENCES auto_emails
) STRICT, WITHOUT ROWID;
CREATE INDEX auto_email_pictures_media ON auto_email_pictures (media_item_id);

-- What one email offered when it went out. A later change of the settings takes nothing back.
CREATE TABLE auto_email_promises (
  auto_email_id TEXT PRIMARY KEY REFERENCES auto_email_people,
  product_id TEXT REFERENCES products,
  more_days INTEGER CHECK (more_days > 0),
  taken_at INTEGER,
  CHECK ((product_id IS NULL) <> (more_days IS NULL))
) STRICT, WITHOUT ROWID;

-- What someone answered to one email, in the words of the company's own language at that time.
CREATE TABLE auto_email_answers (
  auto_email_id TEXT PRIMARY KEY REFERENCES auto_email_people,
  answer TEXT NOT NULL,
  note TEXT,
  at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- One row per message to one person. dedupe_key means the same message is never sent twice.
CREATE TABLE messages (
  message_id TEXT PRIMARY KEY,
  merchant_id TEXT REFERENCES merchants,    -- NULL: a sign-in code or a message to staff
  person_id TEXT NOT NULL REFERENCES people,
  channel TEXT NOT NULL CHECK (channel IN ('email','sms','push','in_app')),
  purpose TEXT NOT NULL CHECK (purpose IN ('service','marketing')),
  kind TEXT NOT NULL,
  dedupe_key TEXT NOT NULL UNIQUE,
  thread_id TEXT REFERENCES threads,
  state TEXT NOT NULL CHECK (state IN ('queued','sent','delivered','failed','skipped','uncertain')),
  skip_reason TEXT CHECK (skip_reason IN ('no_consent','suppressed','quiet_hours_passed','no_address','cap','import_run','no_longer_true')),
  provider_ref TEXT,
  content_json TEXT,                        -- RenderedMessage; cleared after policy.keep_message_days
  created_at INTEGER NOT NULL,
  settled_at INTEGER
) STRICT;
CREATE INDEX messages_person ON messages (person_id, created_at);
CREATE INDEX messages_provider ON messages (provider_ref) WHERE provider_ref IS NOT NULL;

-- Which emails about the board someone wants. Without a row, all of them.
CREATE TABLE board_emails (
  person_id TEXT PRIMARY KEY REFERENCES people,
  own INTEGER NOT NULL CHECK (own IN (0,1)),    -- about their own tasks and hours
  team INTEGER NOT NULL CHECK (team IN (0,1))   -- about those of everyone, for who leads
) STRICT;

-- Staff who want the numbers of the reports by email.
CREATE TABLE report_emails (
  person_id TEXT PRIMARY KEY REFERENCES people,
  every TEXT NOT NULL CHECK (every IN ('week','month')),
  studio_id TEXT REFERENCES studios,        -- NULL: all that they may see
  sent_until TEXT NOT NULL                  -- the last day an email was about
) STRICT;

CREATE TABLE threads (
  thread_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  subject TEXT NOT NULL,
  assigned_to TEXT REFERENCES people,
  state TEXT NOT NULL CHECK (state IN ('open','waiting','done')),
  last_at INTEGER NOT NULL
) STRICT;

CREATE TABLE thread_posts (
  post_id TEXT PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES threads,
  author_id TEXT NOT NULL REFERENCES people,
  body TEXT NOT NULL,
  at INTEGER NOT NULL,
  read_at INTEGER
) STRICT;
CREATE INDEX thread_posts_thread ON thread_posts (thread_id, at);

---------------------------------------------------------------- video and live
CREATE TABLE videos (
  video_id TEXT PRIMARY KEY,
  provider_ref TEXT NOT NULL UNIQUE,        -- its number at the service that keeps and streams it
  player TEXT,                              -- where that service plays it. NULL: not known yet
  copy_json TEXT NOT NULL,                  -- LocalizedCopy
  state TEXT NOT NULL CHECK (state IN ('uploading','processing','ready','failed','archived')),
  percent INTEGER NOT NULL CHECK (percent BETWEEN 0 AND 100), -- how much of it is made ready
  seconds INTEGER CHECK (seconds > 0),
  access TEXT NOT NULL CHECK (access IN ('everyone','chosen')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;

-- Who may watch one that is not for everyone: whoever has one of these now.
CREATE TABLE video_products (
  video_id TEXT NOT NULL REFERENCES videos,
  product_id TEXT NOT NULL REFERENCES products,
  PRIMARY KEY (video_id, product_id)
) STRICT, WITHOUT ROWID;

-- And these people, by name.
CREATE TABLE video_people (
  video_id TEXT NOT NULL REFERENCES videos,
  person_id TEXT NOT NULL REFERENCES people,
  PRIMARY KEY (video_id, person_id)
) STRICT, WITHOUT ROWID;

-- What a new video begins with.
CREATE TABLE video_usual (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  access_json TEXT NOT NULL                 -- VideoAccess, without people
) STRICT;

-- Webinars and meetings, each in a live room on our own page.
CREATE TABLE live_events (
  live_event_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  kind TEXT NOT NULL CHECK (kind IN ('webinar','meeting')),
  copy_json TEXT NOT NULL,                  -- LocalizedCopy
  language TEXT NOT NULL,                   -- the host speaks it
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  at_once INTEGER NOT NULL CHECK (at_once IN (0,1)), -- it began when it was made
  seats INTEGER CHECK (seats > 0),          -- of a webinar
  host_id TEXT REFERENCES people,
  elsewhere TEXT,                           -- every link leads there instead
  gift_json TEXT,                           -- LiveGift, for guests who stay long enough
  origin TEXT NOT NULL,                     -- our own address, for the links in emails
  made_by TEXT NOT NULL REFERENCES people,
  stopped_at INTEGER,                       -- called off, or ended for everyone
  place_ref TEXT,                           -- where the room is at the service. NULL: none yet
  room_ref TEXT,
  host_seen_at INTEGER,
  guest_seen_at INTEGER,                    -- when one was let in last
  closed_at INTEGER,
  counted_at INTEGER,                       -- who came is known to the end
  hour_from INTEGER,                        -- entries through the one link of a meeting since then
  hour_entries INTEGER NOT NULL DEFAULT 0,
  invites INTEGER NOT NULL DEFAULT 0,
  troubles_json TEXT NOT NULL DEFAULT '{}', -- how often something went wrong, by its kind
  totals_json TEXT,                         -- the numbers, which stay when the guests are forgotten
  forgotten_at INTEGER,
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  CHECK (ends_at > starts_at),
  CHECK ((kind = 'webinar') = (seats IS NOT NULL)),
  CHECK ((place_ref IS NULL) = (room_ref IS NULL))
) STRICT;
CREATE INDEX live_events_day ON live_events (studio_id, starts_at);

-- Those who signed up for a webinar. Deleted 90 days after it.
CREATE TABLE live_guests (
  live_guest_id TEXT PRIMARY KEY,
  live_event_id TEXT NOT NULL REFERENCES live_events,
  person_id TEXT REFERENCES people,         -- once the mailbox turned out to be theirs
  given_name TEXT NOT NULL,
  family_name TEXT NOT NULL,
  email TEXT NOT NULL,
  language TEXT NOT NULL,
  news_at INTEGER,                          -- a yes to news by email, and the words they agreed to
  news_words TEXT,
  signed_up_at INTEGER NOT NULL,
  link_sent_at INTEGER NOT NULL,
  links_sent INTEGER NOT NULL,              -- how often, by signing up
  stopped_at INTEGER,                       -- cannot come: no more emails, and the seat is free
  opened_at INTEGER,
  minutes INTEGER,
  claim TEXT CHECK (claim IN ('asked','given','too_short','not_new','had_one')),
  claimed_at INTEGER,
  UNIQUE (live_event_id, email),
  CHECK ((news_at IS NULL) = (news_words IS NULL))
) STRICT;
CREATE INDEX live_guests_person ON live_guests (person_id) WHERE person_id IS NOT NULL;

-- Whoever got something for coming to a webinar, long after the list of its guests is gone.
CREATE TABLE live_gifts (
  person_id TEXT NOT NULL REFERENCES people,
  mailbox_hash TEXT NOT NULL,               -- keyed. Someone with two addresses of one mailbox is one
  given_at INTEGER NOT NULL,
  PRIMARY KEY (person_id, mailbox_hash)
) STRICT;

CREATE TABLE collections (
  collection_id TEXT PRIMARY KEY,
  copy_json TEXT NOT NULL,
  position INTEGER NOT NULL
) STRICT;

CREATE TABLE collection_videos (
  collection_id TEXT NOT NULL REFERENCES collections,
  video_id TEXT NOT NULL REFERENCES videos,
  position INTEGER NOT NULL,
  PRIMARY KEY (collection_id, video_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE video_progress (
  person_id TEXT NOT NULL REFERENCES people,
  video_id TEXT NOT NULL REFERENCES videos,
  second INTEGER NOT NULL,
  finished_at INTEGER,
  watched_seconds INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (person_id, video_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE live_rooms (
  live_room_id TEXT PRIMARY KEY,
  mode TEXT NOT NULL CHECK (mode IN ('interactive','broadcast')),
  provider_ref TEXT UNIQUE,
  state TEXT NOT NULL CHECK (state IN ('planned','ready','live','closed','forgotten')),
  record INTEGER NOT NULL CHECK (record IN (0,1)),
  opens_at INTEGER NOT NULL,
  closes_at INTEGER NOT NULL
) STRICT;

CREATE TABLE live_visits (
  live_room_id TEXT NOT NULL REFERENCES live_rooms,
  person_id TEXT NOT NULL REFERENCES people,
  joined_at INTEGER NOT NULL,
  left_at INTEGER,
  PRIMARY KEY (live_room_id, person_id, joined_at)
) STRICT, WITHOUT ROWID;

---------------------------------------------------------------- social and outside connections
CREATE TABLE connections (
  connection_id TEXT PRIMARY KEY,
  service TEXT NOT NULL CHECK (service IN ('stripe','google_calendar','google_drive','google_business','meta','threads','tiktok','youtube','pinterest','linkedin','mailchimp','quickbooks','zoom','cloudflare_email','resend','twilio','realtimekit','cloudflare_stream','mindbody','arketa')),
  studio_id TEXT REFERENCES studios,
  merchant_id TEXT REFERENCES merchants,
  person_id TEXT REFERENCES people,         -- an instructor's own calendar
  app_version INTEGER NOT NULL DEFAULT 1,   -- how we work with it: core::linked::AppVersion
  outside_account TEXT,                     -- the provider's own id of the account, or a public key
  outside_name TEXT,                        -- what a person knows the account by
  outside_place TEXT,                       -- what we write in there, such as a calendar that we made
  credentials_sealed TEXT,                  -- Sealed; never leaves the store except to an adapter
  via TEXT NOT NULL CHECK (via IN ('own_app','broker','key','platform')),
  state TEXT NOT NULL CHECK (state IN ('connecting','working','needs_sign_in','paused','removed')),
  switches_json TEXT NOT NULL,              -- ConnectionSwitches: each write that has been turned on
  last_ok_at INTEGER,
  last_fault_json TEXT,                     -- LinkTrouble or ServiceFault, without values
  created_at INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX one_stripe ON connections (merchant_id) WHERE service = 'stripe' AND state <> 'removed';
-- A merchant has one account at the system that its studios leave.
CREATE UNIQUE INDEX one_old_system ON connections (merchant_id)
  WHERE service IN ('mindbody','arketa') AND state <> 'removed';
-- The whole company has one of each app that is connected on the page for it.
CREATE UNIQUE INDEX one_link ON connections (service)
  WHERE service IN ('google_calendar','google_drive','mailchimp','quickbooks','zoom') AND person_id IS NULL AND state <> 'removed';

-- Each person connects one calendar of their own.
CREATE UNIQUE INDEX one_own_calendar ON connections (person_id)
  WHERE service = 'google_calendar' AND person_id IS NOT NULL AND state <> 'removed';

CREATE UNIQUE INDEX one_twilio ON connections (merchant_id) WHERE service = 'twilio' AND state <> 'removed';

-- The studio's own account at Twilio, beside its keys.
CREATE TABLE text_accounts (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  registration TEXT NOT NULL CHECK (registration IN ('none','waiting','approved','refused','unknown')),
  hears INTEGER NOT NULL CHECK (hears IN (0,1)),
  checked_at INTEGER NOT NULL,
  monthly_parts INTEGER NOT NULL CHECK (monthly_parts >= 0)
) STRICT, WITHOUT ROWID;

-- When someone works on tasks, by the clock of the company. Without a row, as most offices do.
CREATE TABLE work_hours (
  person_id TEXT PRIMARY KEY REFERENCES people,
  hours_json TEXT NOT NULL                  -- WorkHours
) STRICT;

CREATE TABLE own_calendars (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  looked_at INTEGER NOT NULL,               -- when it was last compared with what the person has there
  seen_hash TEXT NOT NULL                   -- of the tasks, classes and hours that it was compared with
) STRICT;

-- Times for tasks, in the calendar of a person.
CREATE TABLE task_blocks (
  connection_id TEXT NOT NULL REFERENCES connections,
  outside_event TEXT NOT NULL,
  task_id TEXT NOT NULL,                    -- no reference: what is there of a task that is gone has to go too
  title TEXT NOT NULL,                      -- as it was sent
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('ours','theirs','gone','leaving')),
  PRIMARY KEY (connection_id, outside_event)
) STRICT, WITHOUT ROWID;

CREATE TABLE calendar_links (
  connection_id TEXT NOT NULL REFERENCES connections,
  session_id TEXT NOT NULL,                 -- no reference: a session that is gone still has to be taken out there
  outside_event TEXT NOT NULL,
  content_hash TEXT NOT NULL,
  ends_at INTEGER NOT NULL,                 -- as it was sent. What is over stays there
  refused_at INTEGER,                       -- this content was not taken. It is tried again hours later
  PRIMARY KEY (connection_id, session_id)
) STRICT, WITHOUT ROWID;

-- Who is in the list of people that a connected newsletter tool has. Only of people of the company:
-- an address that is nobody's here is never written down.
CREATE TABLE audience_links (
  connection_id TEXT NOT NULL REFERENCES connections,
  address TEXT NOT NULL,                    -- in small letters
  state TEXT NOT NULL CHECK (state IN ('on','left')),
  people_json TEXT NOT NULL,                -- Id<Person>[]: for whom it was sent. A no there is theirs, wherever they moved
  said_at INTEGER,                          -- the answer here that this stands for. NULL if it is nobody's any more
  left_at INTEGER,                          -- when they left, by the clock there
  content_hash TEXT NOT NULL,               -- of what was sent. Empty if it was not we who sent it
  refused_at INTEGER,                       -- this content was not taken. It is tried again hours later
  PRIMARY KEY (connection_id, address)
) STRICT, WITHOUT ROWID;

CREATE TABLE audience_reads (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  read_json TEXT NOT NULL                   -- AudienceRead: how far we have read what people chose there
) STRICT, WITHOUT ROWID;

-- The files that a connected drive has from us.
CREATE TABLE folder_files (
  connection_id TEXT NOT NULL REFERENCES connections,
  file_key TEXT NOT NULL,                   -- what it is, such as 'money/<merchant>/2026-11'
  outside_file TEXT,                        -- its id there. NULL while there is nothing to say
  content_hash TEXT NOT NULL,               -- of what was sent. Empty until we know that it arrived
  is_final INTEGER NOT NULL CHECK (is_final IN (0,1)), -- it never changes again, or a person removed it there
  checked_at INTEGER NOT NULL,              -- when it was last compared with what we have here
  refused_at INTEGER,                       -- it was not taken. It is tried again hours later
  PRIMARY KEY (connection_id, file_key)
) STRICT, WITHOUT ROWID;

---------------------------------------------------------------- marketing hub (section 14)
-- A page or profile at a network. Until the network lets us post, a person does it by hand.
CREATE TABLE channels (
  channel_id TEXT PRIMARY KEY,
  network TEXT NOT NULL CHECK (network IN ('instagram','facebook','google_business','tiktok','youtube','threads','pinterest','linkedin')),
  name TEXT NOT NULL,
  link TEXT,                                -- its public page
  studio_id TEXT REFERENCES studios,        -- NULL: the whole company. Its clock is the studio's, or the company's
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

-- The weekly times of a channel. "Next free time" takes the first one that no other post has.
CREATE TABLE posting_times (
  channel_id TEXT NOT NULL REFERENCES channels,
  weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6), -- 0 is Monday
  local_time TEXT NOT NULL,                 -- 09:30
  PRIMARY KEY (channel_id, weekday, local_time)
) STRICT, WITHOUT ROWID;

-- "January launch": posts, emails, pages and offers with one goal, one budget of dates and one result.
CREATE TABLE marketing_plans (
  plan_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  tag TEXT NOT NULL UNIQUE,                 -- the campaign name in every link; never changes
  goal_json TEXT,                           -- PlanGoal: a measure and a target
  from_on TEXT NOT NULL,
  until_on TEXT NOT NULL,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

-- A thought worth keeping. It becomes a post for each channel it goes to.
CREATE TABLE ideas (
  idea_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  note TEXT NOT NULL,
  plan_id TEXT REFERENCES marketing_plans,
  author_id TEXT NOT NULL REFERENCES people,
  created_at INTEGER NOT NULL,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE social_posts (
  social_post_id TEXT PRIMARY KEY,
  channel_id TEXT NOT NULL REFERENCES channels,
  idea_id TEXT REFERENCES ideas,
  plan_id TEXT REFERENCES marketing_plans,
  kind TEXT NOT NULL CHECK (kind IN ('text','image','carousel','reel','story','video')),
  body_json TEXT NOT NULL,                  -- PostBody: title, text, first comment
  state TEXT NOT NULL CHECK (state IN ('draft','waiting_approval','scheduled','reminded','publishing','published','failed','uncertain','cancelled')),
  publish_at INTEGER,                       -- before approval, the time that is asked for
  author_id TEXT NOT NULL REFERENCES people,
  approved_by TEXT REFERENCES people,       -- cleared when the words change, so it asks again
  approver_note TEXT,                       -- why it was sent back
  published_at INTEGER,
  link TEXT,                                -- where it stands
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  CHECK (state NOT IN ('scheduled','reminded') OR (publish_at IS NOT NULL AND approved_by IS NOT NULL))
) STRICT;
CREATE INDEX social_posts_time ON social_posts (publish_at);
CREATE INDEX social_posts_channel ON social_posts (channel_id, publish_at);
CREATE INDEX social_posts_idea ON social_posts (idea_id);
CREATE INDEX social_posts_published ON social_posts (channel_id, published_at)
  WHERE state = 'published';

CREATE TABLE social_measures (
  social_post_id TEXT NOT NULL REFERENCES social_posts,
  on_day TEXT NOT NULL,
  measure TEXT NOT NULL CHECK (measure IN ('views','reach','likes','comments','shares','saves','clicks')),
  value INTEGER NOT NULL,
  PRIMARY KEY (social_post_id, on_day, measure)
) STRICT, WITHOUT ROWID;

-- Comments and mentions from channels, in the same inbox as client messages.
CREATE TABLE social_comments (
  comment_id TEXT PRIMARY KEY,
  connection_id TEXT NOT NULL REFERENCES connections,
  social_post_id TEXT REFERENCES social_posts,
  outside_id TEXT NOT NULL,
  author_name TEXT NOT NULL,
  body TEXT NOT NULL,
  at INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('new','answered','hidden','ignored')),
  assigned_to TEXT REFERENCES people,
  UNIQUE (connection_id, outside_id)
) STRICT;

CREATE TABLE social_replies (
  reply_id TEXT PRIMARY KEY,
  comment_id TEXT NOT NULL REFERENCES social_comments,
  author_id TEXT NOT NULL REFERENCES people,
  body TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('sending','sent','failed','uncertain')),
  provider_ref TEXT,
  at INTEGER NOT NULL
) STRICT;

-- Pictures, clips and texts to use again.
CREATE TABLE media_items (
  media_item_id TEXT PRIMARY KEY,
  file_id TEXT NOT NULL UNIQUE REFERENCES files,
  title TEXT NOT NULL,
  alt_text TEXT NOT NULL,                   -- what a screen reader says, empty until someone writes it
  people TEXT NOT NULL CHECK (people IN ('nobody','agreed','not_asked_yet')),
  credit TEXT NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;
-- What the front desk knows someone by. Each person has one at most.
CREATE TABLE person_photos (
  person_id TEXT PRIMARY KEY REFERENCES people,
  photo_file_id TEXT NOT NULL UNIQUE REFERENCES files ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
CREATE INDEX files_person ON files (person_id) WHERE person_id IS NOT NULL;
-- A small copy of a picture, for lists and websites. The browser of whoever adds it makes it.
CREATE TABLE small_pictures (
  media_item_id TEXT PRIMARY KEY REFERENCES media_items,
  small_file_id TEXT NOT NULL UNIQUE REFERENCES files
) STRICT, WITHOUT ROWID;
CREATE TABLE clips (                        -- what a video has beside its file
  file_id TEXT PRIMARY KEY REFERENCES files,
  seconds INTEGER NOT NULL,
  part_bytes INTEGER NOT NULL               -- every part but the last is this long
) STRICT;
CREATE TABLE clip_uploads (                 -- gone once the clip is ready, or after a day
  file_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  bytes INTEGER NOT NULL,
  part_bytes INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('open','given_up'))
) STRICT;
CREATE TABLE clip_upload_parts (
  file_id TEXT NOT NULL REFERENCES clip_uploads,
  number INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('coming','here')),
  since INTEGER NOT NULL,
  PRIMARY KEY (file_id, number)
) STRICT;
-- Words to find a picture or clip by, in small letters.
CREATE TABLE media_tags (
  media_item_id TEXT NOT NULL REFERENCES media_items,
  name TEXT NOT NULL,
  PRIMARY KEY (media_item_id, name)
) STRICT, WITHOUT ROWID;

-- The feed a studio shows on its site.
CREATE TABLE social_feeds (
  feed_id TEXT PRIMARY KEY,
  channel_id TEXT NOT NULL REFERENCES channels,
  name TEXT NOT NULL,
  hashtag TEXT,                             -- only posts with it; small letters, no sign
  most INTEGER NOT NULL CHECK (most BETWEEN 1 AND 24),
  layout TEXT NOT NULL CHECK (layout IN ('grid','row')),
  version INTEGER NOT NULL
) STRICT;
CREATE TABLE social_feed_hidden (
  feed_id TEXT NOT NULL REFERENCES social_feeds,
  social_post_id TEXT NOT NULL REFERENCES social_posts,
  PRIMARY KEY (feed_id, social_post_id)
) STRICT, WITHOUT ROWID;
-- Later: what is read from the network, for posts that did not go through the hub.
CREATE TABLE social_feed_items (
  feed_id TEXT NOT NULL REFERENCES social_feeds,
  outside_id TEXT NOT NULL,
  position INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('image','video','carousel')),
  caption TEXT NOT NULL,
  link TEXT NOT NULL,
  picture_file_id TEXT NOT NULL REFERENCES files, -- our own copy: the provider's addresses expire
  posted_at INTEGER NOT NULL,
  hidden INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0,1)),
  PRIMARY KEY (feed_id, outside_id)
) STRICT, WITHOUT ROWID;

-- "When this happens, draft that." Makes drafts only, unless a channel is listed in publishes_itself.
CREATE TABLE recipes (
  recipe_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  trigger_json TEXT NOT NULL,               -- RecipeTrigger: an event kind, or a time before a session
  filter_json TEXT NOT NULL,                -- RecipeFilter
  drafts_json TEXT NOT NULL,                -- list of DraftSpec
  publishes_itself_json TEXT NOT NULL,      -- list of connection ids; empty by default
  active INTEGER NOT NULL CHECK (active IN (0,1)),
  version INTEGER NOT NULL
) STRICT;
-- One run for each thing that set it off, so a repeated event drafts once.
CREATE TABLE recipe_runs (
  recipe_id TEXT NOT NULL REFERENCES recipes,
  about TEXT NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (recipe_id, about)
) STRICT, WITHOUT ROWID;

-- Short links: /l/<code>. Counts clicks and carries the campaign tags.
CREATE TABLE short_links (
  code TEXT PRIMARY KEY,
  target TEXT NOT NULL,
  plan_id TEXT REFERENCES marketing_plans,
  source TEXT NOT NULL,
  medium TEXT NOT NULL,
  clicks INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- The plan that a discount code belongs to. A sale with the code counts for that plan.
CREATE TABLE plan_codes (
  discount_id TEXT PRIMARY KEY REFERENCES discounts,
  plan_id TEXT NOT NULL REFERENCES marketing_plans
) STRICT, WITHOUT ROWID;
CREATE INDEX plan_codes_plan ON plan_codes (plan_id);

-- The discount code that a short link brings along, so that nobody has to type it.
CREATE TABLE link_codes (
  code TEXT PRIMARY KEY REFERENCES short_links,
  discount_id TEXT NOT NULL REFERENCES discounts
) STRICT, WITHOUT ROWID;

-- The plan whose link brought someone, as their own browser said after they signed in. Nobody who
-- did not sign in is stored. A booking counts for the last arrival before it.
CREATE TABLE plan_arrivals (
  person_id TEXT NOT NULL REFERENCES people,
  arrived_at INTEGER NOT NULL,
  plan_id TEXT NOT NULL REFERENCES marketing_plans,
  source TEXT NOT NULL,
  medium TEXT NOT NULL,
  is_new INTEGER NOT NULL CHECK (is_new IN (0,1)), -- it led to a new account
  PRIMARY KEY (person_id, arrived_at)
) STRICT, WITHOUT ROWID;
CREATE INDEX plan_arrivals_plan ON plan_arrivals (plan_id);
CREATE INDEX plan_arrivals_age ON plan_arrivals (arrived_at);

---------------------------------------------------------------- flags
CREATE TABLE flags (
  flag_key TEXT PRIMARY KEY,                -- its name in code, such as new-heading
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  purpose TEXT NOT NULL CHECK (purpose IN ('release','kill_switch','experiment','access','other')),
  value_kind TEXT NOT NULL CHECK (value_kind IN ('switch','text','number','data')),
  variations_json TEXT NOT NULL,            -- list of Variation
  for_sites INTEGER NOT NULL CHECK (for_sites IN (0,1)), -- whether a web page may ask for it
  tags_json TEXT NOT NULL,
  keeper_id TEXT REFERENCES people,         -- whom to ask about it
  state TEXT NOT NULL CHECK (state IN ('active','deprecated','archived')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;

-- Every setting a flag ever had. The newest one of each environment counts.
CREATE TABLE flag_settings (
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  version INTEGER NOT NULL,
  setting_json TEXT NOT NULL,               -- Setting
  note TEXT NOT NULL,                       -- why, in the words of whoever changed it
  changed_by TEXT REFERENCES people,        -- empty when Openmind did it
  changed_at INTEGER NOT NULL,
  is_now INTEGER NOT NULL CHECK (is_now IN (0,1)), -- the newest one
  PRIMARY KEY (flag_key, environment, version)
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX flag_settings_now ON flag_settings (environment, flag_key) WHERE is_now = 1;

CREATE TABLE flag_segments (
  segment_key TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  rules_json TEXT NOT NULL,                 -- Segment
  version INTEGER NOT NULL
) STRICT;

-- Those whom a segment names, whatever its rules say.
CREATE TABLE flag_segment_keys (
  segment_key TEXT NOT NULL REFERENCES flag_segments,
  kind TEXT NOT NULL,                       -- visitor, person, or a kind of the site's own
  key TEXT NOT NULL,
  is_in INTEGER NOT NULL CHECK (is_in IN (0,1)),
  until INTEGER,                            -- from then on only the rules count
  PRIMARY KEY (segment_key, kind, key)
) STRICT, WITHOUT ROWID;
CREATE INDEX flag_segments_of ON flag_segment_keys (kind, key);

-- The flags whose live setting only changes with a second person.
CREATE TABLE flag_two_people (
  flag_key TEXT PRIMARY KEY REFERENCES flags
) STRICT, WITHOUT ROWID;

-- Changes that wait for a time or a second person.
CREATE TABLE flag_plans (
  flag_plan_id TEXT PRIMARY KEY,
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  steps_json TEXT NOT NULL,                 -- list of FlagStep
  variations_json TEXT NOT NULL,            -- as they were when it was planned
  note TEXT NOT NULL,
  due_at INTEGER,                           -- empty for as soon as it is approved
  state TEXT NOT NULL CHECK (state IN ('asked','planned','done','failed','cancelled')),
  made_by TEXT NOT NULL REFERENCES people,
  made_at INTEGER NOT NULL,
  decided_by TEXT REFERENCES people,        -- who approved or cancelled it
  ended_at INTEGER                          -- when it was done, failed or was cancelled
) STRICT;
CREATE INDEX flag_plans_waiting ON flag_plans (due_at) WHERE state = 'planned';
CREATE INDEX flag_plans_of ON flag_plans (flag_key, made_at);

-- Another service turns a flag on or off by calling an address that holds a secret.
CREATE TABLE flag_triggers (
  flag_trigger_id TEXT PRIMARY KEY,
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  turns_on INTEGER NOT NULL CHECK (turns_on IN (0,1)),
  token_hash TEXT NOT NULL UNIQUE,
  made_by TEXT NOT NULL REFERENCES people,
  made_at INTEGER NOT NULL,
  used_at INTEGER,
  uses INTEGER NOT NULL,
  ended_at INTEGER                          -- it does nothing any more, but the history names it
) STRICT;
CREATE INDEX flag_triggers_of ON flag_triggers (flag_key);

CREATE TABLE metrics (
  metric_key TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  measure_json TEXT NOT NULL,               -- Measure: what it counts never changes
  is_archived INTEGER NOT NULL CHECK (is_archived IN (0,1)),
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE flag_tests (
  flag_test_id TEXT PRIMARY KEY,
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  rule_id TEXT,                             -- empty for everyone whom no rule fits
  plan_json TEXT NOT NULL,                  -- FlagTestPlan
  state TEXT NOT NULL CHECK (state IN ('draft','running','ended','cancelled')),
  by_person INTEGER NOT NULL CHECK (by_person IN (0,1)), -- each person counts once, not each browser
  compared_json TEXT NOT NULL,              -- the variations and shares at the start
  why_ended TEXT CHECK (why_ended IN ('stopped','got_worse','shares_wrong','flag_changed','finished','too_few')),
  worse_metric TEXT REFERENCES metrics,
  created_at INTEGER NOT NULL,
  started_at INTEGER,
  ended_at INTEGER,
  found_json TEXT,                          -- what it found, kept when it ends
  version INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX flag_tests_running ON flag_tests (flag_key, environment, coalesce(rule_id, ''))
  WHERE state = 'running';

-- One visitor in one test, known only by keyed hashes. Deleted 30 days after the end.
CREATE TABLE flag_test_units (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  person_hash TEXT,                         -- once they signed in, so that an order counts
  variation TEXT NOT NULL,
  seen_at INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, unit_hash)
) STRICT, WITHOUT ROWID;
CREATE INDEX flag_test_units_of ON flag_test_units (flag_test_id, person_hash)
  WHERE person_hash IS NOT NULL;

-- How many saw each variation, so that nobody has to count them every few minutes.
CREATE TABLE flag_test_seen (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  variation TEXT NOT NULL,
  visitors INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, variation)
) STRICT, WITHOUT ROWID;

-- What pages said already, so that a request that comes twice counts once.
CREATE TABLE flag_test_events (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  event_hash TEXT NOT NULL,
  PRIMARY KEY (flag_test_id, event_hash)
) STRICT, WITHOUT ROWID;

-- What a visitor did, for each metric.
CREATE TABLE flag_test_values (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  metric_key TEXT NOT NULL REFERENCES metrics,
  times INTEGER NOT NULL,
  total INTEGER NOT NULL,
  value INTEGER NOT NULL,                   -- the one number that counts
  PRIMARY KEY (flag_test_id, unit_hash, metric_key)
) STRICT, WITHOUT ROWID;

-- How many with this variation have this number, and had that one in as long a time before.
CREATE TABLE flag_test_sums (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  metric_key TEXT NOT NULL REFERENCES metrics,
  variation TEXT NOT NULL,
  before INTEGER NOT NULL,                  -- 0 where it is not known or not asked for
  value INTEGER NOT NULL,
  visitors INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, metric_key, variation, before, value)
) STRICT, WITHOUT ROWID;

-- What someone did before they saw the test, for each metric that makes up for it.
CREATE TABLE flag_test_before (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  metric_key TEXT NOT NULL REFERENCES metrics,
  value INTEGER NOT NULL,
  PRIMARY KEY (flag_test_id, unit_hash, metric_key)
) STRICT, WITHOUT ROWID;

-- What the plan of a test asks to know of its visitors, such as their country.
CREATE TABLE flag_test_traits (
  flag_test_id TEXT NOT NULL REFERENCES flag_tests,
  unit_hash TEXT NOT NULL,
  trait TEXT NOT NULL,                      -- the kind and the attribute, such as visitor.country
  value TEXT NOT NULL,
  PRIMARY KEY (flag_test_id, unit_hash, trait)
) STRICT, WITHOUT ROWID;

-- To find the largest groups.
CREATE INDEX flag_test_traits_by ON flag_test_traits (flag_test_id, trait, value);

-- How often pages showed each variation on each day, as they say.
CREATE TABLE flag_days (
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  on_day TEXT NOT NULL,
  variation TEXT NOT NULL,
  times INTEGER NOT NULL,
  PRIMARY KEY (flag_key, environment, on_day, variation)
) STRICT, WITHOUT ROWID;
CREATE INDEX flag_days_old ON flag_days (on_day);

---------------------------------------------------------------- experiments
CREATE TABLE experiments (
  experiment_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  place TEXT NOT NULL CHECK (place IN ('page','block','site_slot','message','offer_copy')),
  place_ref TEXT NOT NULL,                  -- a page, a block, a slot name on an outside site, a campaign
  goal TEXT NOT NULL CHECK (goal IN ('clicked','schedule_seen','signed_up','booked','bought','message_opened','message_clicked')),
  goal_days INTEGER NOT NULL CHECK (goal_days BETWEEN 1 AND 60),
  state TEXT NOT NULL CHECK (state IN ('draft','running','paused','decided','cancelled')),
  winner_id TEXT REFERENCES experiment_versions,
  started_at INTEGER,
  ended_at INTEGER,
  version INTEGER NOT NULL,
  CHECK ((state = 'decided') = (winner_id IS NOT NULL))
) STRICT;
CREATE UNIQUE INDEX one_experiment_per_place ON experiments (place, place_ref) WHERE state IN ('running','paused');

-- The A/B tests whose shares move to the better version each day.
CREATE TABLE experiment_moving (
  experiment_id TEXT PRIMARY KEY REFERENCES experiments
) STRICT, WITHOUT ROWID;

CREATE TABLE experiment_versions (
  experiment_version_id TEXT PRIMARY KEY,
  experiment_id TEXT NOT NULL REFERENCES experiments,
  name TEXT NOT NULL,
  is_present INTEGER NOT NULL CHECK (is_present IN (0,1)), -- what is there today, and the answer to every problem
  content_json TEXT NOT NULL,               -- VersionContent
  share_bps INTEGER NOT NULL CHECK (share_bps BETWEEN 0 AND 10000)
) STRICT;
CREATE UNIQUE INDEX one_present ON experiment_versions (experiment_id) WHERE is_present = 1;

-- One row per visitor per test. The unit is a keyed hash, not a person.
CREATE TABLE experiment_units (
  experiment_id TEXT NOT NULL REFERENCES experiments,
  unit_hash TEXT NOT NULL,
  experiment_version_id TEXT NOT NULL REFERENCES experiment_versions,
  seen_at INTEGER NOT NULL,
  goal_at INTEGER,
  PRIMARY KEY (experiment_id, unit_hash)
) STRICT, WITHOUT ROWID;

-- Kept after the units are deleted.
CREATE TABLE experiment_days (
  experiment_version_id TEXT NOT NULL REFERENCES experiment_versions,
  on_day TEXT NOT NULL,                     -- on the company's clock
  seen INTEGER NOT NULL,
  goals INTEGER NOT NULL,
  PRIMARY KEY (experiment_version_id, on_day)
) STRICT, WITHOUT ROWID;

---------------------------------------------------------------- sites (section 16)
CREATE TABLE sites (
  site_id TEXT PRIMARY KEY,
  studio_id TEXT REFERENCES studios,        -- NULL: the whole company
  name TEXT NOT NULL,
  origins_json TEXT NOT NULL,               -- list of whole origins, each in one site only
  returns_json TEXT NOT NULL,               -- list of whole addresses the hosted page may send someone back to
  allows_json TEXT NOT NULL,                -- SiteAllows: sign_in, payment
  created_at INTEGER NOT NULL,
  removed_at INTEGER,                       -- the row stays, because orders name it
  version INTEGER NOT NULL
) STRICT;

-- Only in a try-out studio, where everything outside is made up. The row is written when the database
-- is empty, and never later, so a real instance can't become one, nor one a real instance.
CREATE TABLE try_outs (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  made_at INTEGER NOT NULL
) STRICT;

-- What a try-out studio would have sent. The oldest go when there are too many.
CREATE TABLE try_out_mails (
  mail_no INTEGER PRIMARY KEY,
  to_email TEXT NOT NULL,                   -- only at example.com
  subject TEXT NOT NULL,
  body TEXT NOT NULL,
  sent_at INTEGER NOT NULL
) STRICT;
CREATE INDEX try_out_mails_of ON try_out_mails(to_email, mail_no);

-- What the made-up provider of cards of a try-out studio knows: its payments and its cards.
CREATE TABLE try_out_cards (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  known_json TEXT NOT NULL
) STRICT;

-- Of a website's own server. Each says by itself which site it is for and when it ends, so the key is
-- not kept. It opens nothing: it lets limits count the visitors behind that server.
CREATE TABLE site_keys (
  site_key_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  ended_at INTEGER
) STRICT;

-- What only a site hosted by us has.
CREATE TABLE hosted_sites (
  site_id TEXT PRIMARY KEY REFERENCES sites,
  theme_json TEXT NOT NULL,                 -- Theme tokens
  live_release_id TEXT REFERENCES site_releases
) STRICT, WITHOUT ROWID;

-- What starts the build of an outside site.
CREATE TABLE site_rebuilds (
  site_id TEXT PRIMARY KEY REFERENCES sites,
  hook_sealed TEXT NOT NULL,                -- an address. Whoever knows it can start the build
  host TEXT NOT NULL,                       -- what is shown of it
  seen TEXT,                                -- the mark of the snapshot when it was last started
  asked_at INTEGER,
  went_well INTEGER CHECK (went_well IN (0,1)) -- NULL: no answer yet
) STRICT, WITHOUT ROWID;

-- A visitor who signed in on an outside site. Apart from auth_sessions, so that it can never be
-- taken for a full sign-in: it opens only client actions marked StudioSites.
CREATE TABLE site_sessions (
  site_session_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  person_id TEXT NOT NULL REFERENCES people,
  origin TEXT NOT NULL,
  renewal_number INTEGER,                   -- of the newest cookie, which we signed. The one before works for a minute more, for a second tab. NULL: kept in the tab only
  renewed_at INTEGER,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;
CREATE INDEX site_sessions_person ON site_sessions (person_id);

-- A sign-in on a site that has begun, or a code to use a saved card there. Apart from auth_challenges, so a code of one never fits the other.
CREATE TABLE site_challenges (
  challenge_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  origin TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('email_code','grant','saved_card')),
  subject_hash TEXT NOT NULL,               -- of the address; for a grant, of its code
  address_sealed TEXT,                      -- a code to sign in: where it goes
  language TEXT,
  person_id TEXT REFERENCES people,         -- a grant: who signed in on the hosted page. A saved card: the buyer
  order_id TEXT REFERENCES orders,          -- a saved card: the one order the code is for. Its newest row counts
  opened_hash TEXT,                         -- a saved card: of the secret that the right code gave. Such a row stays until its order ends
  created_at INTEGER NOT NULL,              -- the newest of an order counts. Rows stay for a day, to count them
  verifier_challenge TEXT,                  -- a grant: PKCE S256
  attempts_left INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER,
  from_hash TEXT,                           -- a code to sign in: of the address together with the network that asked for it
  CHECK ((kind = 'grant') = (verifier_challenge IS NOT NULL)),
  CHECK ((kind = 'saved_card') = (order_id IS NOT NULL)),
  CHECK ((kind = 'email_code') = (person_id IS NULL)),
  CHECK ((kind = 'email_code') = (address_sealed IS NOT NULL))
) STRICT;
CREATE INDEX site_challenges_expiry ON site_challenges (expires_at);
CREATE INDEX site_challenges_order ON site_challenges (order_id) WHERE order_id IS NOT NULL;

-- A person goes from our page to a website with its own server, by OpenID Connect. The code opens
-- one site_sessions row, and says for as long as that lasts what the website may be told.
CREATE TABLE openid_codes (
  code_hash TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  person_id TEXT NOT NULL REFERENCES people,
  callback TEXT NOT NULL,                   -- where the person was sent back to
  scopes_json TEXT NOT NULL,                -- OpenIdScope[]
  nonce TEXT,                               -- made by the website, and given back in the ID token
  verifier_challenge TEXT,                  -- PKCE S256
  signed_in_at INTEGER NOT NULL,            -- when the person last showed us who they are
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,              -- of the code. The row stays as long as what it began
  used_at INTEGER,
  site_session_id TEXT REFERENCES site_sessions, -- what it began. NULL: nothing yet, or it was called off
  CHECK (nonce IS NOT NULL OR verifier_challenge IS NOT NULL)
) STRICT, WITHOUT ROWID;
CREATE INDEX openid_codes_person ON openid_codes (person_id);
CREATE UNIQUE INDEX openid_codes_session ON openid_codes (site_session_id) WHERE site_session_id IS NOT NULL;
CREATE INDEX openid_codes_expiry ON openid_codes (expires_at);

-- An order of a site that is paid in the payment box, and what credit pays of it. The rest is for a card.
CREATE TABLE box_orders (
  order_id TEXT PRIMARY KEY REFERENCES orders,
  credit_cents INTEGER NOT NULL CHECK (credit_cents >= 0),
  left_at INTEGER                           -- the person gave it up. No other card is tried
) STRICT, WITHOUT ROWID;

-- A bill that is paid in the payment box of a website. It stays owed whatever happens there, so
-- the box has an end of its own. The newest opening is in place of the one before.
CREATE TABLE box_bills (
  order_id TEXT PRIMARY KEY REFERENCES box_orders,
  site_id TEXT NOT NULL REFERENCES sites,
  origin TEXT NOT NULL,                     -- the page it was opened on
  ends_at INTEGER NOT NULL,                 -- also names the one ticket that is good
  tries_before INTEGER NOT NULL CHECK (tries_before >= 0) -- payments of the bill before this opening
) STRICT, WITHOUT ROWID;

-- What a payment in the box is made with, so that a lost request can be sent again just the same.
CREATE TABLE box_payments (
  payment_id TEXT PRIMARY KEY REFERENCES payments,
  confirmation_token TEXT,                  -- Stripe's name for what was typed. Useless without our key
  payment_method_id TEXT REFERENCES payment_methods, -- or a saved card
  keeps_card INTEGER NOT NULL CHECK (keeps_card IN (0,1)),
  network_hash TEXT,                        -- of the box's call. NULL after a day
  CHECK ((confirmation_token IS NULL) <> (payment_method_id IS NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX box_payments_network ON box_payments (network_hash) WHERE network_hash IS NOT NULL;

-- Declined cards in the box, to be counted for a person and a network. Deleted after a day.
CREATE TABLE card_declines (
  payment_id TEXT NOT NULL REFERENCES payments,
  at INTEGER NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  network_hash TEXT NOT NULL,
  PRIMARY KEY (payment_id, at)
) STRICT, WITHOUT ROWID;
CREATE INDEX card_declines_person ON card_declines (person_id, at);
CREATE INDEX card_declines_network ON card_declines (network_hash, at);

-- An order that began on a site, with the site's own few words about it.
CREATE TABLE site_orders (
  order_id TEXT PRIMARY KEY REFERENCES orders,
  site_id TEXT NOT NULL REFERENCES sites,
  origin TEXT NOT NULL,
  site_data_json TEXT NOT NULL              -- at most 10 short texts. Never acted on
) STRICT;

CREATE TABLE site_pages (
  page_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  locale TEXT NOT NULL,
  path TEXT NOT NULL,
  translation_of TEXT REFERENCES site_pages,
  draft_json TEXT NOT NULL,                 -- PageBody: a tree of typed blocks, with title and description
  in_menu INTEGER CHECK (in_menu >= 0),
  hide_from_search INTEGER NOT NULL DEFAULT 0 CHECK (hide_from_search IN (0,1)),
  archived_at INTEGER,
  updated_by_kind TEXT NOT NULL CHECK (updated_by_kind IN ('person','agent','import')),
  updated_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  UNIQUE (site_id, locale, path)
) STRICT;

-- A published site never changes. Publishing makes a new release; going back points to an old one.
CREATE TABLE site_releases (
  site_release_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  number INTEGER NOT NULL,
  snapshot_file_id TEXT NOT NULL REFERENCES files,
  note TEXT NOT NULL,
  published_by TEXT NOT NULL REFERENCES people,
  published_at INTEGER NOT NULL,
  UNIQUE (site_id, number)
) STRICT;

CREATE TABLE site_redirects (
  site_id TEXT NOT NULL REFERENCES sites,
  from_path TEXT NOT NULL,
  to_path TEXT NOT NULL,
  kind INTEGER NOT NULL CHECK (kind IN (301,302)),
  PRIMARY KEY (site_id, from_path)
) STRICT, WITHOUT ROWID;

-- Contact, partner, rental and other enquiries, from any site.
CREATE TABLE inquiries (
  inquiry_id TEXT PRIMARY KEY,
  site_id TEXT REFERENCES sites,
  studio_id TEXT REFERENCES studios,
  form_id TEXT NOT NULL,
  form_version INTEGER NOT NULL,
  person_id TEXT REFERENCES people,
  answers_json TEXT NOT NULL,               -- FormAnswers
  stage TEXT NOT NULL CHECK (stage IN ('new','talking','won','lost','spam')),
  assigned_to TEXT REFERENCES people,
  visit_id TEXT REFERENCES visits_web,
  created_at INTEGER NOT NULL,
  FOREIGN KEY (form_id, form_version) REFERENCES forms (form_id, version)
) STRICT;

---------------------------------------------------------------- agents and other software (section 15)
CREATE TABLE api_clients (
  api_client_id TEXT PRIMARY KEY,           -- for a published client: the address of its metadata
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('metadata_document','registered','key')),
  redirects_json TEXT NOT NULL,             -- list of addresses it may send a person back to
  created_by TEXT NOT NULL REFERENCES people,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;

-- What one person let one program do. Never more than the person may do themselves.
CREATE TABLE api_grants (
  api_grant_id TEXT PRIMARY KEY,
  api_client_id TEXT NOT NULL REFERENCES api_clients,
  person_id TEXT NOT NULL REFERENCES people,
  scopes_json TEXT NOT NULL,                -- list of ApiScope
  refresh_number INTEGER NOT NULL,          -- which refresh token is the current one; 0: not connected yet
  refreshed_at INTEGER,
  granted_at INTEGER NOT NULL,
  last_used_at INTEGER,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;
CREATE INDEX api_grants_person ON api_grants (person_id);

CREATE TABLE api_tokens (
  token_hash TEXT PRIMARY KEY,
  api_grant_id TEXT NOT NULL REFERENCES api_grants,
  resource TEXT NOT NULL,
  expires_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE auth_codes (
  code_hash TEXT PRIMARY KEY,
  api_grant_id TEXT NOT NULL REFERENCES api_grants,
  challenge TEXT NOT NULL,                  -- PKCE S256
  redirect TEXT NOT NULL,
  resource TEXT NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
) STRICT, WITHOUT ROWID;

-- A set of changes proposed together. It is looked at, then applied whole or not at all. An open one
-- past its time counts as expired.
CREATE TABLE change_sets (
  change_set_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  api_grant_id TEXT REFERENCES api_grants,
  person_id TEXT NOT NULL REFERENCES people,
  changes_json TEXT NOT NULL,               -- list of ProposedChange, at most 50
  previews_json TEXT NOT NULL,              -- list of ChangePreview: what they did when last tried
  needs_person INTEGER NOT NULL CHECK (needs_person IN (0,1)),
  state TEXT NOT NULL CHECK (state IN ('open','applied','refused')),
  decided_by TEXT REFERENCES people,
  decided_at INTEGER,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  CHECK ((state = 'open') = (decided_at IS NULL))
) STRICT;
CREATE INDEX change_sets_time ON change_sets (created_at);

-- Servers of the studio's own that are told what happens.
CREATE TABLE webhook_targets (
  webhook_target_id TEXT PRIMARY KEY,
  url TEXT NOT NULL,
  kinds_json TEXT NOT NULL,                 -- list of public event kinds
  secret_number INTEGER NOT NULL,           -- the secrets are made from the root key and this
  old_secret_until INTEGER,                 -- until then the one before signs too
  sent_seq INTEGER NOT NULL,                -- of events: all up to this one are settled
  created_by TEXT NOT NULL REFERENCES people,
  last_ok_at INTEGER,
  failing_since INTEGER,
  paused_at INTEGER                         -- after a day of failing
) STRICT;

---------------------------------------------------------------- staff administration
CREATE TABLE shifts (
  shift_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT REFERENCES people,         -- NULL: open, to be taken
  duty TEXT NOT NULL,
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  published INTEGER NOT NULL CHECK (published IN (0,1)),
  CHECK (ends_at > starts_at)
) STRICT;
CREATE INDEX shifts_time ON shifts (studio_id, starts_at);

CREATE TABLE time_entries (
  time_entry_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  shift_id TEXT REFERENCES shifts,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  note TEXT,
  approved_by TEXT REFERENCES people,
  statement_id TEXT REFERENCES pay_statements
) STRICT;
CREATE UNIQUE INDEX one_open_entry ON time_entries (person_id) WHERE ended_at IS NULL;

-- A list of tasks that starts by a rule: a new instructor, a new workshop, each month's end.
CREATE TABLE playbooks (
  playbook_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  starts_on TEXT NOT NULL CHECK (starts_on IN ('new_staff','new_course_run','month_end','new_rental','by_hand')),
  steps_json TEXT NOT NULL,                 -- list of PlaybookStep: title, role, days before or after
  active INTEGER NOT NULL CHECK (active IN (0,1)),
  version INTEGER NOT NULL
) STRICT;

---------------------------------------------------------------- receipts from outside
CREATE TABLE webhook_receipts (
  service TEXT NOT NULL,
  outside_id TEXT NOT NULL,
  received_at INTEGER NOT NULL,
  handled_at INTEGER,
  PRIMARY KEY (service, outside_id)
) STRICT, WITHOUT ROWID;

---------------------------------------------------------------- tracking and growth
CREATE TABLE visits_web (
  visit_id TEXT PRIMARY KEY,
  site_id TEXT REFERENCES sites,
  visitor_hash TEXT NOT NULL,
  person_id TEXT REFERENCES people,
  campaign_source TEXT,
  campaign_medium TEXT,
  campaign_name TEXT,
  landing_path TEXT NOT NULL,
  started_at INTEGER NOT NULL
) STRICT;

CREATE TABLE attributions (
  order_id TEXT PRIMARY KEY REFERENCES orders,
  visit_id TEXT REFERENCES visits_web,
  campaign_id TEXT REFERENCES campaigns,
  plan_id TEXT REFERENCES marketing_plans,
  social_post_id TEXT REFERENCES social_posts,
  model TEXT NOT NULL CHECK (model IN ('last_known_touch'))
) STRICT;

-- What a client gets for bringing a friend, and what the friend gets off the first sale.
CREATE TABLE referral_offers (
  merchant_id TEXT PRIMARY KEY REFERENCES merchants,
  is_on INTEGER NOT NULL CHECK (is_on IN (0,1)),
  kind TEXT NOT NULL CHECK (kind IN ('percent','amount')),
  value INTEGER NOT NULL CHECK (value > 0), -- bps or cents
  reward_cents INTEGER NOT NULL CHECK (reward_cents > 0),
  version INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- The code that a client passes on. It is the same at every merchant.
CREATE TABLE referral_codes (
  code TEXT PRIMARY KEY COLLATE NOCASE,
  person_id TEXT NOT NULL UNIQUE REFERENCES people
) STRICT, WITHOUT ROWID;

-- Sales to friends. The reward is what was promised when the friend bought.
CREATE TABLE referrals (
  order_id TEXT PRIMARY KEY REFERENCES orders,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  referrer_id TEXT NOT NULL REFERENCES people,
  friend_id TEXT NOT NULL REFERENCES people,
  reward_cents INTEGER NOT NULL CHECK (reward_cents > 0),
  state TEXT NOT NULL CHECK (state IN ('waiting','rewarded','refused')),
  move_id TEXT REFERENCES credit_moves,
  created_at INTEGER NOT NULL,
  CHECK ((state = 'rewarded') = (move_id IS NOT NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX referrals_friend ON referrals (friend_id);
CREATE INDEX referrals_referrer ON referrals (referrer_id);
CREATE INDEX referrals_waiting ON referrals (created_at) WHERE state = 'waiting';

-- The rows of the board, such as "Marketing", and the kinds of task, such as "Newsletter". The company
-- chooses both. One change writes the whole list, so both have one version.
CREATE TABLE board_settings (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  version INTEGER NOT NULL
) STRICT;
CREATE TABLE task_lanes (
  task_lane_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  position INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;
CREATE TABLE task_kinds (
  task_kind_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  minutes INTEGER NOT NULL CHECK (minutes > 0), -- what one usually takes
  position INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;

-- Something larger, which takes several tasks.
CREATE TABLE projects (
  project_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  name TEXT NOT NULL,
  led_by TEXT REFERENCES people,
  starts_on TEXT,
  due_on TEXT,
  state TEXT NOT NULL CHECK (state IN ('open','done','dropped')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX projects_studio ON projects (studio_id);

CREATE TABLE tasks (
  task_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  title TEXT NOT NULL,
  notes TEXT NOT NULL,
  task_lane_id TEXT REFERENCES task_lanes,  -- NULL: in no lane
  task_kind_id TEXT REFERENCES task_kinds,
  project_id TEXT REFERENCES projects,
  assigned_to TEXT REFERENCES people,       -- NULL: nobody yet
  state TEXT NOT NULL CHECK (state IN ('backlog','todo','in_progress','in_review','done','cancelled')),
  place INTEGER NOT NULL,                   -- its order in the column
  priority TEXT NOT NULL CHECK (priority IN ('high','medium','low')),
  review TEXT NOT NULL CHECK (review IN ('needed','not_needed')),
  starts_on TEXT,
  due_on TEXT,
  minutes INTEGER CHECK (minutes > 0),      -- NULL: what its kind usually takes
  created_at INTEGER NOT NULL,
  closed_at INTEGER,                        -- when it was done or cancelled
  version INTEGER NOT NULL,
  carried_from TEXT,                        -- the Monday of the week it did not fit into, until it is planned anew
  CHECK ((closed_at IS NOT NULL) = (state IN ('done','cancelled')))
) STRICT;
CREATE INDEX tasks_column ON tasks (studio_id, state, place);
CREATE INDEX tasks_closed ON tasks (studio_id, closed_at);
CREATE INDEX tasks_project ON tasks (project_id, state);

-- What was said about a task, and what was changed: from what, to what. Never changed itself.
CREATE TABLE task_log (
  task_log_id INTEGER PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks,
  person_id TEXT NOT NULL REFERENCES people,
  by_program INTEGER NOT NULL CHECK (by_program IN (0,1)), -- an agent did it for the person
  at INTEGER NOT NULL,
  what TEXT NOT NULL CHECK (what IN ('comment','made','state','title','notes','lane','kind','project','person','priority','review','starts_on','due_on','minutes')),
  was TEXT,
  is_now TEXT                               -- a value, an id, or the words of a comment
) STRICT;
CREATE INDEX task_log_task ON task_log (task_id, task_log_id);

-- The hours someone works outside of classes and the front desk. A week begins when its first line is
-- written.
CREATE TABLE time_weeks (
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  monday TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('open','sent','approved')),
  reason TEXT,                              -- why it is longer than the longest week should be
  returned_because TEXT,
  sent_at INTEGER,
  decided_by TEXT REFERENCES people,        -- who approved it, or gave it back
  decided_at INTEGER,
  version INTEGER NOT NULL,
  PRIMARY KEY (studio_id, person_id, monday)
) STRICT;
CREATE INDEX time_weeks_waiting ON time_weeks (studio_id, state, monday);

-- A line is never changed or deleted: a new one takes its place, and the old one is taken away. So all
-- that was ever written is still here.
CREATE TABLE time_lines (
  time_line_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  day TEXT NOT NULL,
  task_id TEXT REFERENCES tasks,            -- NULL: something else, which the note says
  minutes INTEGER NOT NULL CHECK (minutes BETWEEN 1 AND 1440),
  note TEXT NOT NULL,
  replaces TEXT REFERENCES time_lines,
  written_by TEXT NOT NULL REFERENCES people,
  written_at INTEGER NOT NULL,
  removed_by TEXT REFERENCES people,
  removed_at INTEGER,
  CHECK (task_id IS NOT NULL OR note <> ''),
  CHECK ((removed_at IS NULL) = (removed_by IS NULL))
) STRICT;
CREATE INDEX time_lines_day ON time_lines (person_id, day) WHERE removed_at IS NULL;
CREATE INDEX time_lines_studio ON time_lines (studio_id, day) WHERE removed_at IS NULL;
CREATE INDEX time_lines_task ON time_lines (task_id, minutes) WHERE removed_at IS NULL;
CREATE INDEX time_lines_replaces ON time_lines (replaces) WHERE replaces IS NOT NULL;

CREATE TABLE hour_limits (
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  usual_minutes INTEGER,
  most_minutes INTEGER,                     -- more than this needs a reason
  PRIMARY KEY (studio_id, person_id)
) STRICT;

CREATE TABLE pay_periods (
  studio_id TEXT PRIMARY KEY REFERENCES studios,
  first_monday TEXT NOT NULL,               -- of any one of them
  weeks INTEGER NOT NULL CHECK (weeks BETWEEN 1 AND 5)
) STRICT;

---------------------------------------------------------------- import
-- One move from another system. A merchant has one at a time, and all its files, rows and names stay
-- with it, so a second reading updates and never doubles.
CREATE TABLE imports (
  import_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios, -- where its classes are
  source TEXT NOT NULL CHECK (source IN ('mindbody','arketa','csv','openmind')),
  future_uses TEXT NOT NULL CHECK (future_uses IN ('already_taken','not_yet')),
  state TEXT NOT NULL CHECK (state IN ('open','applied','moved','undone')),
  round INTEGER NOT NULL,                   -- how often it was read
  step_json TEXT,                           -- Step: what the job does next. NULL: it waits for a person
  fault TEXT,                               -- why the last step failed
  signed_json TEXT,                         -- SignedOff: autopay is off, and why what differs may stay
  started_by TEXT NOT NULL REFERENCES people,
  started_at INTEGER NOT NULL,
  moved_at INTEGER,
  bills_from INTEGER,                       -- when a person let the first bills go out
  counts_json TEXT,                         -- list of Count, as of when it last came to rest
  cards_asked_at INTEGER,                   -- when the members without a card were last asked for one
  fetched_json TEXT                         -- Fetched: when the old system was last read directly, and what it said everything of
) STRICT;
CREATE UNIQUE INDEX one_import ON imports (merchant_id) WHERE state <> 'undone';

-- A file someone brought. Its bytes are in the bucket, and are deleted 60 days after the move.
CREATE TABLE import_files (
  file_id TEXT PRIMARY KEY,
  import_id TEXT NOT NULL REFERENCES imports,
  name TEXT NOT NULL,
  bytes INTEGER NOT NULL CHECK (bytes > 0),
  part_bytes INTEGER NOT NULL CHECK (part_bytes > 0),
  parts_here INTEGER NOT NULL DEFAULT 0,    -- they come in order
  layout_json TEXT,                         -- Layout: what it is about, and its columns
  head_json TEXT,                           -- Head: the names of its columns and some values of each
  read_in INTEGER,                          -- the round it was read in. NULL: not yet
  rows_read INTEGER NOT NULL DEFAULT 0,
  added_at INTEGER NOT NULL
) STRICT;
CREATE INDEX import_files_of ON import_files (import_id, read_in);

CREATE TABLE import_rows (
  import_id TEXT NOT NULL REFERENCES imports,
  part TEXT NOT NULL,                       -- ImportPart, closed set in code
  outside_id TEXT NOT NULL,
  other_name TEXT,                          -- how rows of other files may name it, such as an email
  who TEXT,                                 -- the client it is about: their outside id, or an email
  record_json TEXT NOT NULL,                -- Record
  record_hash TEXT NOT NULL,
  troubles_json TEXT NOT NULL,              -- list of Trouble
  verdict TEXT NOT NULL CHECK (verdict IN ('unchecked','create','link','update','same','gone','left_out','over','problem')),
  sort TEXT NOT NULL,                       -- the order in which rows of one part are worked on
  round INTEGER NOT NULL,                   -- the last round it was in
  our_id TEXT,
  made INTEGER NOT NULL DEFAULT 0 CHECK (made IN (0,1)), -- 1: the import made ours, so undoing removes it
  applied_json TEXT,                        -- the record as it was last brought over
  ours_since INTEGER,                       -- when its line changed over. No later reading touches it
  PRIMARY KEY (import_id, part, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX import_rows_verdict ON import_rows (import_id, part, verdict, sort);
CREATE INDEX import_rows_other ON import_rows (import_id, part, other_name) WHERE other_name IS NOT NULL;
CREATE INDEX import_rows_who ON import_rows (import_id, part, who)
  WHERE who IS NOT NULL AND part NOT IN ('past_visits', 'past_sales');
CREATE INDEX import_rows_ours ON import_rows (our_id) WHERE our_id IS NOT NULL;
CREATE INDEX import_rows_troubled ON import_rows (import_id, part, outside_id) WHERE troubles_json <> '[]';
CREATE INDEX import_rows_round ON import_rows (import_id, part, round);

-- What an import made and the old system still keeps, by its id here: it is not in the books, and
-- pays for nothing.
CREATE VIEW followed AS
SELECT our_id FROM import_rows JOIN imports USING (import_id)
WHERE our_id IS NOT NULL AND made = 1 AND ours_since IS NULL AND state IN ('open','applied');

-- What a booking that runs here took from a pass that the old system still keeps: a pass of its own.
-- For as long as that system has yet to take the visit, it is held back from the other one.
CREATE TABLE split_passes (
  entitlement_id TEXT PRIMARY KEY REFERENCES entitlements,
  import_id TEXT NOT NULL REFERENCES imports,
  part TEXT NOT NULL CHECK (part IN ('passes','memberships')), -- the row of the other pass
  outside_id TEXT NOT NULL,
  on_day TEXT NOT NULL,                     -- of the place in the old system, whatever changes here
  ends_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX split_passes_import ON split_passes (import_id);

-- Practice: what the old system did, and what our rules would have done with the same.
CREATE TABLE practice (
  import_id TEXT NOT NULL REFERENCES imports,
  question TEXT NOT NULL CHECK (question IN ('booking','cancel','bill')),
  part TEXT NOT NULL,                       -- ImportPart, closed set in code
  outside_id TEXT NOT NULL,                 -- of import_rows. A bill has its day behind it
  line TEXT NOT NULL CHECK (line IN ('workshops','private_sessions','classes')),
  person_id TEXT NOT NULL REFERENCES people,
  service_id TEXT REFERENCES services,
  starts_at INTEGER,
  at INTEGER NOT NULL,                      -- when it was done there
  theirs_json TEXT,                         -- PracticeAnswer. NULL: not looked at yet
  ours_json TEXT,
  differs INTEGER NOT NULL DEFAULT 0 CHECK (differs IN (0,1)),
  note TEXT,                                -- why the difference is fine
  noted_by TEXT REFERENCES people,
  noted_at INTEGER,
  PRIMARY KEY (import_id, question, part, outside_id),
  CHECK ((theirs_json IS NULL) = (ours_json IS NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX practice_open ON practice (import_id, at, outside_id) WHERE ours_json IS NULL;
CREATE INDEX practice_differs ON practice (import_id, at, outside_id) WHERE differs = 1;
CREATE INDEX practice_cancels ON practice (service_id, starts_at) WHERE question = 'cancel';

-- When bookings were read. One that was made before the reading before the last says nothing new.
CREATE TABLE practice_readings (
  import_id TEXT NOT NULL REFERENCES imports,
  part TEXT NOT NULL,                       -- ImportPart
  round INTEGER NOT NULL,
  last_at INTEGER NOT NULL,                 -- when its file came
  before_at INTEGER,                        -- the same of the reading before
  PRIMARY KEY (import_id, part)
) STRICT, WITHOUT ROWID;

-- What the old system told by itself of bookings and cancels. Never a name or an email.
CREATE TABLE old_notices (
  import_id TEXT NOT NULL REFERENCES imports,
  message_id TEXT NOT NULL,                 -- its own number, so one that comes twice counts once
  kind TEXT NOT NULL CHECK (kind IN ('booked','cancelled','unknown')),
  class_id TEXT,                            -- these three as the old system calls them
  who TEXT,
  booking_id TEXT,
  at INTEGER,                               -- when it was done there
  late INTEGER CHECK (late IN (0,1)),       -- NULL: nobody said
  places INTEGER,
  taken INTEGER,
  fields_json TEXT,                         -- of an unknown shape: the names of its fields, no values
  heard_at INTEGER NOT NULL,
  PRIMARY KEY (import_id, message_id),
  CHECK ((kind = 'unknown') = (at IS NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX old_notices_class ON old_notices (import_id, class_id, who);
CREATE INDEX old_notices_booking ON old_notices (import_id, booking_id) WHERE booking_id IS NOT NULL;
CREATE INDEX old_notices_heard ON old_notices (import_id, heard_at);
CREATE INDEX old_notices_unknown ON old_notices (import_id, heard_at) WHERE kind = 'unknown';

-- A booking that a reading found new, and of which no notice had come.
CREATE TABLE unheard_bookings (
  import_id TEXT NOT NULL REFERENCES imports,
  outside_id TEXT NOT NULL,
  found_at INTEGER NOT NULL,
  PRIMARY KEY (import_id, outside_id)
) STRICT, WITHOUT ROWID;

-- What the names of the old system stand for. A person decides each.
CREATE TABLE import_names (
  import_id TEXT NOT NULL REFERENCES imports,
  kind TEXT NOT NULL CHECK (kind IN ('service','staff','room','pass','membership','appointment')),
  plain TEXT NOT NULL,                      -- in small letters without signs
  name TEXT NOT NULL,
  decision TEXT NOT NULL CHECK (decision IN ('open','ours','create','leave_out')),
  our_id TEXT,
  made INTEGER NOT NULL DEFAULT 0 CHECK (made IN (0,1)),
  decided_by TEXT REFERENCES people,
  PRIMARY KEY (import_id, kind, plain)
) STRICT, WITHOUT ROWID;

-- What happened before the move. Shown on the client's page and in reports; never in the journal.
CREATE TABLE past_visits (
  import_id TEXT NOT NULL REFERENCES imports,
  outside_id TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  service_name TEXT NOT NULL,
  instructor_name TEXT,
  on_day TEXT NOT NULL,
  outcome TEXT NOT NULL CHECK (outcome IN ('attended','no_show','late_cancelled','cancelled','unknown')),
  PRIMARY KEY (import_id, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX past_visits_person ON past_visits (person_id, on_day);
CREATE INDEX past_visits_day ON past_visits (import_id, on_day);

CREATE TABLE past_sales (
  import_id TEXT NOT NULL REFERENCES imports,
  outside_id TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  on_day TEXT NOT NULL,
  description TEXT NOT NULL,
  paid_with TEXT,
  total_cents INTEGER NOT NULL,
  PRIMARY KEY (import_id, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX past_sales_person ON past_sales (person_id, on_day);

-- Who took everything along, and when. The files are made while they are read, so nothing else is
-- kept of it.
CREATE TABLE exports (
  export_id TEXT PRIMARY KEY,
  by_person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX exports_at ON exports (at);


-- Where a move stands. There is one row at most: the old side's ticket or the new side's copy.
CREATE TABLE moves (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  side TEXT NOT NULL CHECK (side IN ('old','new')),
  state TEXT NOT NULL CHECK (state IN (
    'open','taken','stopping','stopped','moved',
    'ready','rehearsing','rehearsed','going','copying','arrived')),
  facts_json TEXT NOT NULL,                 -- OldSide or NewSide
  changed_at INTEGER NOT NULL
) STRICT;

-- What a "no" said while the instance was stopped or moved. One for each person or phone number.
CREATE TABLE kept_noes (
  kind TEXT NOT NULL CHECK (kind IN ('email','text')),
  about TEXT NOT NULL,                      -- what makes it one for each person or phone
  request_json TEXT NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (kind, about)
) STRICT, WITHOUT ROWID;

-- Addresses that this instance had before it came here.
CREATE TABLE moved_from (
  address TEXT PRIMARY KEY,
  at INTEGER NOT NULL,
  is_told INTEGER NOT NULL CHECK (is_told IN (0,1)),
  claim_sealed TEXT                         -- the claim that tells the old side it works, until it heard
) STRICT;

---------------------------------------------------------------- engine room
-- Work for the outside world, written in the same transaction as the change that needs it.
CREATE TABLE effects (
  effect_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,                       -- Effect variant name
  effect_json TEXT NOT NULL,                -- Effect
  merchant_id TEXT REFERENCES merchants,    -- held back unless this merchant is live; NULL: company-wide set-up work
  class TEXT NOT NULL CHECK (class IN ('background','waited_for')),
  once_key TEXT NOT NULL UNIQUE,
  repeat TEXT NOT NULL CHECK (repeat IN ('safe','never')),
  lane TEXT NOT NULL,                       -- the one thing it changes, such as a calendar event; never a whole merchant
  state TEXT NOT NULL CHECK (state IN ('waiting','running','done','uncertain','needs_person','failed','dropped')),
  attempt INTEGER NOT NULL DEFAULT 0,
  run_after INTEGER NOT NULL,
  give_up_at INTEGER NOT NULL,
  lease_until INTEGER,
  fault_json TEXT,                          -- ServiceFault
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX effects_due ON effects (state, run_after);
CREATE INDEX effects_lane ON effects (lane, state);
CREATE UNIQUE INDEX one_running_per_lane ON effects (lane) WHERE state = 'running';

-- A kind of service that gives no good answer now: cards, mail, texts or marketing. A line is there only
-- until the next good answer. It holds no one's details.
CREATE TABLE service_troubles (
  lanes TEXT PRIMARY KEY,                   -- Lanes, closed set in code
  since INTEGER NOT NULL,                   -- the first try that failed
  last_at INTEGER NOT NULL,                 -- and the last one
  faults_in_a_row INTEGER NOT NULL,
  rests_until INTEGER NOT NULL              -- before that, nothing else is sent there
) STRICT;

-- Where this instance was last worked at, such as https://studio.example. What is sent when nobody asks
-- for anything, such as a reminder, needs it for its links. One line, or none until an owner does
-- something there.
CREATE TABLE own_address (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  origin TEXT NOT NULL
) STRICT;

-- A long form that someone began: what stood in its fields after the last step. It is nobody's record
-- yet, and only who typed it sees it. It goes once the form is finished, and after two months.
CREATE TABLE started_forms (
  person_id TEXT NOT NULL REFERENCES people,
  procedure TEXT NOT NULL,                  -- Procedure, closed set in code
  about TEXT NOT NULL,                      -- what the form is about, where there can be one for each; else empty
  step INTEGER NOT NULL CHECK (step > 0),   -- the one to go on with
  answers_json TEXT NOT NULL,               -- Answers
  version INTEGER NOT NULL,
  kept_at INTEGER NOT NULL,
  PRIMARY KEY (person_id, procedure, about)
) STRICT, WITHOUT ROWID;

-- Parts of the set-up that this company does not need. What is done is read from the studio itself.
CREATE TABLE left_out_steps (
  part TEXT PRIMARY KEY,                    -- Part, closed set in code
  person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL
) STRICT;

-- Timed work inside the instance. The object's one alarm is set to the earliest due time.
CREATE TABLE jobs (
  job TEXT PRIMARY KEY,                     -- JobName, closed set in code
  next_at INTEGER NOT NULL,
  cursor_json TEXT,
  running_until INTEGER,
  last_ok_at INTEGER,
  last_fault_json TEXT,
  faults_in_a_row INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE command_receipts (
  actor_key TEXT NOT NULL,
  idempotency_key TEXT NOT NULL,
  command TEXT NOT NULL,
  request_hash TEXT NOT NULL,
  answer_json TEXT NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (actor_key, idempotency_key)
) STRICT, WITHOUT ROWID;
CREATE INDEX command_receipts_at ON command_receipts (at); -- kept for a month

-- What happened, in order. Feeds live screens, rules, measures and the audit page.
CREATE TABLE events (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL,                       -- DomainEvent variant name
  studio_id TEXT,
  subject_kind TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  actor_kind TEXT NOT NULL CHECK (actor_kind IN ('visitor','person','agent','job','webhook','import','operator')),
  actor_id TEXT,
  event_json TEXT NOT NULL,                 -- DomainEvent: ids and codes only, no contact details
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX events_subject ON events (subject_kind, subject_id, seq);
CREATE INDEX events_at ON events (at);

CREATE TABLE event_readers (
  reader TEXT PRIMARY KEY,
  seq INTEGER NOT NULL
) STRICT;

-- Who was erased. It outlives a restore, so an old copy cannot bring them back.
CREATE TABLE erasures (
  person_id TEXT PRIMARY KEY,   -- no reference: an old copy may not have them yet, or any more
  called TEXT NOT NULL,         -- what stands in the place of the name
  erased_at INTEGER NOT NULL,
  kept_at INTEGER               -- when the bucket got it too
) STRICT;
-- Keyed hashes of what another system may bring again. They cannot be read back.
CREATE TABLE erased_marks (
  mark TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES erasures (person_id)
) STRICT, WITHOUT ROWID;
-- What another company still has of them. A row goes once it is gone there.
CREATE TABLE erasure_errands (
  errand_id INTEGER PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES erasures (person_id),
  service TEXT NOT NULL CHECK (service IN ('stripe','mailchimp','twilio','files')),
  place TEXT NOT NULL,          -- the merchant, or the connection of mailchimp
  reference TEXT NOT NULL,
  made_at INTEGER NOT NULL,
  tried_at INTEGER,             -- when it last failed
  UNIQUE (service, place, reference)
) STRICT;

-- Copies of this whole database, kept in a bucket.
CREATE TABLE backups (
  backup_id TEXT PRIMARY KEY,
  schema_version INTEGER NOT NULL,          -- the number of migrations the copy has seen
  state TEXT NOT NULL CHECK (state IN ('copying','checked','failed','expired')),
  size_bytes INTEGER NOT NULL DEFAULT 0,
  manifest_json TEXT,                       -- how many rows each table had, once it is checked
  trial TEXT CHECK (trial IN ('asked','equal','different')),
  tried_at INTEGER,                         -- when it was last restored in an empty database
  started_at INTEGER NOT NULL
) STRICT;

-- When an old backup came back while there was a newer one. What was newer than it was forgotten then, also
-- that it was paid back. So a backup from in between waits until the newest one of then has come back, and
-- then the row goes.
CREATE TABLE restores (
  at INTEGER PRIMARY KEY,
  backup_id TEXT NOT NULL,                  -- the one that came back
  newest_id TEXT NOT NULL                   -- the newest one then, which is perhaps gone by now
) STRICT;

-- The owner lets our support staff look, for a time. The managed service cannot create one.
CREATE TABLE support_access (
  support_access_id TEXT PRIMARY KEY,
  granted_by TEXT NOT NULL REFERENCES people,
  may TEXT NOT NULL CHECK (may IN ('look','look_and_fix')),
  reason TEXT NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;

CREATE TABLE schema_steps (
  version INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  applied_at INTEGER NOT NULL
) STRICT;

CREATE TABLE schema_readers (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  oldest_step INTEGER NOT NULL CHECK (oldest_step > 0)
) STRICT;

-- What the website's server said that the old system answered, next to what we would have said.
CREATE TABLE old_answers (
  import_id TEXT NOT NULL REFERENCES imports,
  about TEXT NOT NULL CHECK (about IN ('places','client')),
  outside_id TEXT NOT NULL,                 -- the class or client as the old system calls it
  service_id TEXT,                          -- what the class was, kept because a class that is over goes here too. NULL for a client
  starts_at INTEGER,                        -- when the class starts. NULL for a client
  at INTEGER NOT NULL,                      -- when the old system answered
  theirs_json TEXT NOT NULL,                -- SaidSide
  ours_json TEXT NOT NULL,                  -- SaidSide
  differs INTEGER NOT NULL CHECK (differs IN (0,1)),
  differs_since INTEGER,                    -- since when it differs without a break
  PRIMARY KEY (import_id, about, outside_id),
  CHECK ((differs = 1) = (differs_since IS NOT NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX old_answers_differs ON old_answers (import_id, differs_since)
  WHERE differs = 1;

-- The key with which the website's server sends answers. Only its hash is kept.
CREATE TABLE old_answer_keys (
  import_id TEXT PRIMARY KEY REFERENCES imports,
  key_hash TEXT NOT NULL,
  made_at INTEGER NOT NULL,
  made_by TEXT NOT NULL REFERENCES people,
  last_at INTEGER,                          -- when the last answer came
  skipped INTEGER NOT NULL DEFAULT 0,
  unknown INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

-- What becomes of a client whose browser has a connection that a quantum computer could open later.
-- Without the row they are warned. Staff are always refused.
CREATE TABLE older_browsers (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  clients TEXT NOT NULL CHECK (clients IN ('warn','refuse'))
) STRICT;

-- How many browsers had which connection on each day, as they say themselves once a day. Nothing
-- says whose they were.
CREATE TABLE browser_days (
  on_day TEXT NOT NULL,
  of TEXT NOT NULL CHECK (of IN ('staff','client','visitor')),
  connection TEXT NOT NULL CHECK (connection IN ('post_quantum','older','unknown')),
  times INTEGER NOT NULL CHECK (times > 0),
  PRIMARY KEY (on_day, of, connection)
) STRICT, WITHOUT ROWID;

-- A payment that the bank of a client took back, and is not settled. What it paid for stands still.
-- It is worked out from the lines of the balance, so a dispute that is won ends it by itself.
CREATE INDEX balance_lines_dispute ON balance_lines (payment_id) WHERE kind = 'dispute';

-- Staff settled it with the client in another way, so what they bought is good again.
CREATE TABLE settled_disputes (
  payment_id TEXT NOT NULL REFERENCES payments,
  -- All that was ever taken back by then, also what came back since. More stops it again.
  ever_taken_cents INTEGER NOT NULL CHECK (ever_taken_cents > 0),
  reason TEXT NOT NULL,
  by_person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL,
  PRIMARY KEY (payment_id, ever_taken_cents)
) STRICT, WITHOUT ROWID;

CREATE VIEW stopped_payments AS
SELECT p.payment_id, p.order_id, p.amount_cents, d.taken_cents
FROM (SELECT payment_id, -sum(amount_cents) AS taken_cents,
        -sum(min(amount_cents, 0)) AS ever_taken_cents FROM balance_lines
      WHERE kind = 'dispute' GROUP BY payment_id) AS d
  JOIN payments AS p USING (payment_id)
WHERE d.taken_cents > 0
  AND d.ever_taken_cents > coalesce((SELECT max(s.ever_taken_cents) FROM settled_disputes AS s
                                     WHERE s.payment_id = p.payment_id), 0);

-- What someone chose for their own home page. Without a row they see the start for their role.
CREATE TABLE favorites (
  person_id TEXT PRIMARY KEY REFERENCES people,
  keys_json TEXT NOT NULL,                  -- [Slug], in their order. Empty: they want none
  changed_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
