-- Openmind company instance: the whole database, held in one SQLite Durable Object ("CompanyStore").
-- This file is the design's target shape. In code it is split into numbered, once-only migrations,
-- and a test proves that running them all gives exactly this shape.
--
-- Conventions
--   *_id      TEXT, prefixed sortable id made by the IdSource port (per_..., ses_...)
--   *_at      INTEGER, UTC instant in epoch milliseconds
--   *_on      TEXT, calendar day YYYY-MM-DD in the owning studio's time zone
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
  created_at INTEGER NOT NULL
) STRICT;

-- A legal entity that takes money. A one-studio company has one; a franchise has one per franchisee.
CREATE TABLE merchants (
  merchant_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  currency TEXT NOT NULL CHECK (length(currency) = 3),
  provider TEXT NOT NULL CHECK (provider IN ('none','stripe')),
  provider_account TEXT,
  tax_mode TEXT NOT NULL CHECK (tax_mode IN ('none','exclusive','inclusive')),
  state TEXT NOT NULL CHECK (state IN ('setup','live','paused')),
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE studios (
  studio_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  slug TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  time_zone TEXT NOT NULL,                  -- IANA name, checked by jiff
  locale TEXT NOT NULL,
  policy_json TEXT NOT NULL,                -- StudioPolicy (booking window, cancellation, waitlist)
  state TEXT NOT NULL CHECK (state IN ('setup','open','closed')),
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE locations (
  location_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  name TEXT NOT NULL,
  address_json TEXT NOT NULL,               -- PostalAddress
  archived_at INTEGER
) STRICT;

CREATE TABLE rooms (
  room_id TEXT PRIMARY KEY,
  location_id TEXT NOT NULL REFERENCES locations,
  name TEXT NOT NULL,
  capacity INTEGER NOT NULL CHECK (capacity > 0),
  rentable INTEGER NOT NULL DEFAULT 0 CHECK (rentable IN (0,1)),
  archived_at INTEGER
) STRICT;

CREATE TABLE tax_rates (
  tax_rate_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  name TEXT NOT NULL,
  rate_bps INTEGER NOT NULL CHECK (rate_bps BETWEEN 0 AND 10000),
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
  CHECK ((state = 'merged') = (merged_into IS NOT NULL))
) STRICT;
CREATE INDEX people_name ON people (family_name COLLATE NOCASE, given_name COLLATE NOCASE);

-- An address can be shared by a family; only one person can sign in with it.
CREATE TABLE contact_points (
  contact_point_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  kind TEXT NOT NULL CHECK (kind IN ('email','phone')),
  value TEXT NOT NULL,                      -- normalised: lower-case email or E.164
  sign_in INTEGER NOT NULL DEFAULT 0 CHECK (sign_in IN (0,1)),
  is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0,1)),
  verified_at INTEGER,
  UNIQUE (person_id, kind, value)
) STRICT;
CREATE UNIQUE INDEX contact_sign_in ON contact_points (kind, value) WHERE sign_in = 1;
CREATE UNIQUE INDEX contact_primary ON contact_points (person_id, kind) WHERE is_primary = 1;
CREATE INDEX contact_value ON contact_points (kind, value);

CREATE TABLE guardianships (
  guardian_id TEXT NOT NULL REFERENCES people,
  dependent_id TEXT NOT NULL REFERENCES people,
  can_book INTEGER NOT NULL CHECK (can_book IN (0,1)),
  can_pay INTEGER NOT NULL CHECK (can_pay IN (0,1)),
  PRIMARY KEY (guardian_id, dependent_id),
  CHECK (guardian_id <> dependent_id)
) STRICT, WITHOUT ROWID;

-- A role is held in one scope: the whole company or one studio.
CREATE TABLE role_grants (
  role_grant_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  role TEXT NOT NULL CHECK (role IN ('owner','admin','manager','front_desk','instructor','bookkeeper','marketer')),
  studio_id TEXT REFERENCES studios,        -- NULL: the whole company
  granted_by TEXT REFERENCES people,
  granted_at INTEGER NOT NULL,
  revoked_at INTEGER,
  CHECK (role NOT IN ('owner','admin') OR studio_id IS NULL)
) STRICT;
CREATE UNIQUE INDEX role_once ON role_grants (person_id, role, coalesce(studio_id, '')) WHERE revoked_at IS NULL;

CREATE TABLE auth_challenges (
  challenge_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('email_code','passkey_register','passkey_sign_in','oauth_state')),
  subject_hash TEXT NOT NULL,
  secret_hash TEXT NOT NULL,
  data_json TEXT,                           -- ChallengeData
  attempts_left INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
) STRICT;
CREATE INDEX auth_challenges_expiry ON auth_challenges (expires_at);

CREATE TABLE passkeys (
  credential_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  public_key TEXT NOT NULL,
  sign_count INTEGER NOT NULL,
  label TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER
) STRICT;

CREATE TABLE auth_sessions (
  auth_session_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  token_hash TEXT NOT NULL UNIQUE,
  client TEXT NOT NULL CHECK (client IN ('web','ios','android','api')),
  strength TEXT NOT NULL CHECK (strength IN ('email_code','passkey')),
  created_at INTEGER NOT NULL,
  strong_until INTEGER,
  last_seen_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;
CREATE INDEX auth_sessions_person ON auth_sessions (person_id);

CREATE TABLE devices (
  device_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  platform TEXT NOT NULL CHECK (platform IN ('ios','android','web')),
  push_token_sealed TEXT NOT NULL,          -- Sealed
  push_token_hash TEXT NOT NULL UNIQUE,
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
CREATE UNIQUE INDEX tags_name ON tags (kind, name COLLATE NOCASE);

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
  audience TEXT NOT NULL CHECK (audience IN ('all_staff','managers','instructors')),
  sensitive INTEGER NOT NULL CHECK (sensitive IN (0,1)),
  body TEXT NOT NULL,
  author_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0,1))
) STRICT;
CREATE INDEX notes_person ON notes (person_id, created_at);

CREATE TABLE forms (
  form_id TEXT NOT NULL,
  version INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('waiver','intake','feedback')),
  title TEXT NOT NULL,
  body_json TEXT NOT NULL,                  -- FormBody, by locale
  valid_days INTEGER,
  published_at INTEGER,
  PRIMARY KEY (form_id, version)
) STRICT;

CREATE TABLE form_answers (
  form_answer_id TEXT PRIMARY KEY,
  form_id TEXT NOT NULL,
  version INTEGER NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  signed_by TEXT REFERENCES people,         -- the guardian, for a child
  answers_json TEXT NOT NULL,               -- FormAnswers
  signed_name TEXT,
  signed_at INTEGER NOT NULL,
  expires_on TEXT,
  document_file_id TEXT REFERENCES files,
  FOREIGN KEY (form_id, version) REFERENCES forms (form_id, version)
) STRICT;
CREATE INDEX form_answers_person ON form_answers (person_id, form_id);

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
  archived_at INTEGER
) STRICT;

CREATE TABLE service_tags (
  service_id TEXT NOT NULL REFERENCES services,
  tag_id TEXT NOT NULL REFERENCES tags,
  PRIMARY KEY (service_id, tag_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE service_forms (
  service_id TEXT NOT NULL REFERENCES services,
  form_id TEXT NOT NULL,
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
  version INTEGER NOT NULL,
  CHECK (ends_at > starts_at),
  UNIQUE (series_id, series_on)
) STRICT;
CREATE INDEX sessions_time ON sessions (studio_id, starts_at);
CREATE INDEX sessions_state ON sessions (state, ends_at);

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
  holder_kind TEXT NOT NULL CHECK (holder_kind IN ('session','rental','block','outside_calendar')),
  holder_id TEXT NOT NULL,
  hold_expires_at INTEGER,
  CHECK (ends_at > starts_at)
) STRICT;
CREATE INDEX allocations_resource ON allocations (resource_kind, resource_id, starts_at);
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

CREATE TABLE substitution_requests (
  substitution_id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions,
  asked_by TEXT NOT NULL REFERENCES people,
  taken_by TEXT REFERENCES people,
  state TEXT NOT NULL CHECK (state IN ('open','taken','approved','withdrawn','unfilled')),
  asked_at INTEGER NOT NULL,
  settled_at INTEGER
) STRICT;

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
CREATE INDEX bookings_holds ON bookings (hold_expires_at) WHERE hold_expires_at IS NOT NULL;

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
  studio_id TEXT REFERENCES studios,
  includes_video INTEGER NOT NULL DEFAULT 0 CHECK (includes_video IN (0,1)),
  PRIMARY KEY (product_id, line)
) STRICT, WITHOUT ROWID;

CREATE TABLE discounts (
  discount_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  code TEXT COLLATE NOCASE,
  kind TEXT NOT NULL CHECK (kind IN ('percent','amount')),
  value INTEGER NOT NULL CHECK (value > 0), -- bps or cents
  from_at INTEGER NOT NULL,
  until_at INTEGER,
  max_uses INTEGER,
  per_person INTEGER,
  UNIQUE (merchant_id, code)
) STRICT;

CREATE TABLE memberships (
  membership_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  payer_id TEXT NOT NULL REFERENCES people,
  product_id TEXT NOT NULL REFERENCES products,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  state TEXT NOT NULL CHECK (state IN ('pending','active','frozen','past_due','ending','ended')),
  terms_json TEXT NOT NULL,                 -- MembershipTerms as agreed that day: price, interval, commitment
  payment_method_id TEXT REFERENCES payment_methods,
  anchor_day INTEGER NOT NULL CHECK (anchor_day BETWEEN 1 AND 31),
  started_on TEXT NOT NULL,
  next_bill_on TEXT,
  committed_until_on TEXT,
  frozen_from_on TEXT,
  frozen_until_on TEXT,
  end_on TEXT,
  billing_hold TEXT CHECK (billing_hold IN ('import_not_cut_over','no_payment_method','staff')),
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX memberships_person ON memberships (person_id);
CREATE INDEX memberships_due ON memberships (next_bill_on) WHERE state IN ('active','ending','past_due');

-- One row per membership per period. The unique key is what makes double billing impossible.
CREATE TABLE billing_periods (
  membership_id TEXT NOT NULL REFERENCES memberships,
  period_from_on TEXT NOT NULL,
  period_until_on TEXT NOT NULL,            -- exclusive
  amount_cents INTEGER NOT NULL,
  order_id TEXT UNIQUE REFERENCES orders,
  state TEXT NOT NULL CHECK (state IN ('due','paid','retrying','waived','uncollected')),
  attempt INTEGER NOT NULL DEFAULT 0,
  next_try_at INTEGER,
  PRIMARY KEY (membership_id, period_from_on)
) STRICT, WITHOUT ROWID;
CREATE INDEX billing_retry ON billing_periods (next_try_at) WHERE state = 'retrying';

-- The right to attend. A pack gives one; a membership gives one for each period.
CREATE TABLE entitlements (
  entitlement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  product_id TEXT NOT NULL REFERENCES products,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  source TEXT NOT NULL CHECK (source IN ('order','membership','gift','import','courtesy')),
  source_id TEXT,
  uses_granted INTEGER CHECK (uses_granted >= 0), -- NULL: unlimited
  value_cents INTEGER NOT NULL,             -- net of tax; spread over its uses as revenue is earned
  starts_on TEXT,                           -- NULL until first use, when the product starts on first use
  expires_on TEXT,
  state TEXT NOT NULL CHECK (state IN ('active','paused','expired','void')),
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX entitlements_person ON entitlements (person_id, state);
CREATE INDEX entitlements_expiry ON entitlements (expires_on) WHERE state = 'active';

-- Append-only. Uses left = uses_granted - sum(uses).
CREATE TABLE entitlement_uses (
  use_id TEXT PRIMARY KEY,
  entitlement_id TEXT NOT NULL REFERENCES entitlements,
  booking_id TEXT REFERENCES bookings,
  uses INTEGER NOT NULL CHECK (uses <> 0),  -- negative gives a use back
  reason TEXT NOT NULL CHECK (reason IN ('booking','returned','late_cancel_kept','no_show_kept','adjustment')),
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
CREATE INDEX order_lines_order ON order_lines (order_id);

CREATE TABLE discount_uses (
  discount_id TEXT NOT NULL REFERENCES discounts,
  order_id TEXT NOT NULL REFERENCES orders,
  person_id TEXT REFERENCES people,
  amount_cents INTEGER NOT NULL,
  PRIMARY KEY (discount_id, order_id)
) STRICT, WITHOUT ROWID;

-- The payment provider's customer for a person, at one merchant.
CREATE TABLE payment_customers (
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_customer TEXT NOT NULL,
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

CREATE TABLE payments (
  payment_id TEXT PRIMARY KEY,
  order_id TEXT NOT NULL REFERENCES orders,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  tender TEXT NOT NULL CHECK (tender IN ('card','bank','cash','check','gift_card','credit','external')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  fee_cents INTEGER,                        -- NULL until the provider tells us
  state TEXT NOT NULL CHECK (state IN ('starting','needs_client','processing','succeeded','failed','cancelled','uncertain')),
  provider_ref TEXT,
  idempotency_key TEXT NOT NULL UNIQUE,
  failure TEXT,                             -- PaymentFailure code, closed set
  payout_id TEXT REFERENCES payouts,
  created_at INTEGER NOT NULL,
  settled_at INTEGER
) STRICT;
CREATE UNIQUE INDEX payments_provider ON payments (merchant_id, provider_ref) WHERE provider_ref IS NOT NULL;
CREATE INDEX payments_order ON payments (order_id);

CREATE TABLE refunds (
  refund_id TEXT PRIMARY KEY,
  payment_id TEXT NOT NULL REFERENCES payments,
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  destination TEXT NOT NULL CHECK (destination IN ('original','credit','cash')),
  state TEXT NOT NULL CHECK (state IN ('starting','processing','succeeded','failed','uncertain')),
  reason TEXT NOT NULL,
  provider_ref TEXT,
  idempotency_key TEXT NOT NULL UNIQUE,
  by_person_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE disputes (
  dispute_id TEXT PRIMARY KEY,
  payment_id TEXT NOT NULL REFERENCES payments,
  provider_ref TEXT NOT NULL UNIQUE,
  amount_cents INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('open','won','lost')),
  answer_by_at INTEGER,
  opened_at INTEGER NOT NULL
) STRICT;

CREATE TABLE payouts (
  payout_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_ref TEXT NOT NULL,
  amount_cents INTEGER NOT NULL,
  arrives_on TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('on_the_way','arrived','failed')),
  UNIQUE (merchant_id, provider_ref)
) STRICT;

CREATE TABLE gift_cards (
  gift_card_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  code_hash TEXT NOT NULL UNIQUE,
  code_last4 TEXT NOT NULL,
  order_line_id TEXT REFERENCES order_lines,
  recipient_json TEXT,                      -- GiftRecipient
  issued_cents INTEGER NOT NULL CHECK (issued_cents > 0),
  expires_on TEXT,
  state TEXT NOT NULL CHECK (state IN ('active','void'))
) STRICT;

-- Account credit and gift card balances. Append-only; a balance is the sum.
CREATE TABLE stored_value_moves (
  move_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  person_id TEXT REFERENCES people,
  gift_card_id TEXT REFERENCES gift_cards,
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0),
  reason TEXT NOT NULL CHECK (reason IN ('issued','spent','refund','import','adjustment','expired')),
  payment_id TEXT REFERENCES payments,
  at INTEGER NOT NULL,
  CHECK ((person_id IS NULL) <> (gift_card_id IS NULL))
) STRICT;
CREATE INDEX stored_value_person ON stored_value_moves (person_id);
CREATE INDEX stored_value_card ON stored_value_moves (gift_card_id);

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
  reverses TEXT UNIQUE REFERENCES journal_entries,
  created_at INTEGER NOT NULL,
  UNIQUE (kind, source_kind, source_id)
) STRICT;
CREATE INDEX journal_day ON journal_entries (merchant_id, on_day);

CREATE TABLE journal_lines (
  entry_id TEXT NOT NULL REFERENCES journal_entries,
  line INTEGER NOT NULL,
  account TEXT NOT NULL CHECK (account IN ('cash_on_hand','provider_clearing','bank','receivable','deferred_revenue','gift_card_liability','client_credit','tax_payable','tips_payable','instructor_payable','due_between_studios','revenue_classes','revenue_courses','revenue_memberships','revenue_retail','revenue_rental','revenue_video','revenue_fees','breakage_income','processing_fees','instructor_cost','other_expense','dispute_loss','opening_equity')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0), -- debit positive, credit negative; an entry sums to 0
  PRIMARY KEY (entry_id, line)
) STRICT, WITHOUT ROWID;
CREATE INDEX journal_account ON journal_lines (account, entry_id);

CREATE TRIGGER journal_entries_fixed BEFORE UPDATE ON journal_entries BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_entries_kept BEFORE DELETE ON journal_entries BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_fixed BEFORE UPDATE ON journal_lines BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_kept BEFORE DELETE ON journal_lines BEGIN SELECT raise(ABORT, 'journal is append-only'); END;

CREATE TABLE book_closings (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  through_on TEXT NOT NULL,
  closed_by TEXT NOT NULL REFERENCES people,
  closed_at INTEGER NOT NULL,
  PRIMARY KEY (merchant_id, through_on)
) STRICT, WITHOUT ROWID;

CREATE TABLE expenses (
  expense_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT REFERENCES studios,
  on_day TEXT NOT NULL,
  category TEXT NOT NULL CHECK (category IN ('rent','utilities','supplies','marketing','software','insurance','wages','tax','other')),
  payee TEXT NOT NULL,
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  receipt_file_id TEXT REFERENCES files,
  voided_at INTEGER
) STRICT;

---------------------------------------------------------------- instructor pay
CREATE TABLE pay_agreements (
  agreement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  service_id TEXT REFERENCES services,      -- NULL: any service
  terms_json TEXT NOT NULL,                 -- PayTerms, a tagged union
  from_on TEXT NOT NULL,
  until_on TEXT,
  agreed_by TEXT NOT NULL REFERENCES people
) STRICT;
CREATE INDEX pay_agreements_person ON pay_agreements (person_id, from_on);

CREATE TABLE pay_statements (
  statement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  from_on TEXT NOT NULL,
  until_on TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('draft','held','released','sent','paid','dismissed')),
  held_reason TEXT,
  amount_cents INTEGER NOT NULL,
  carry_cents INTEGER NOT NULL,             -- below zero moves to the next statement
  released_by TEXT REFERENCES people,
  paid_on TEXT,
  paid_how TEXT,
  version INTEGER NOT NULL,
  UNIQUE (person_id, merchant_id, from_on, until_on)
) STRICT;

CREATE TABLE pay_lines (
  statement_id TEXT NOT NULL REFERENCES pay_statements,
  line INTEGER NOT NULL,
  session_id TEXT REFERENCES sessions,
  agreement_id TEXT REFERENCES pay_agreements,
  label TEXT NOT NULL,
  calculation_json TEXT NOT NULL,           -- PayCalculation: every number it used
  amount_cents INTEGER NOT NULL,
  PRIMARY KEY (statement_id, line)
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

CREATE TABLE suppressions (
  address_hash TEXT PRIMARY KEY,
  reason TEXT NOT NULL CHECK (reason IN ('bounce','complaint','unsubscribed','erased')),
  at INTEGER NOT NULL
) STRICT;

CREATE TABLE templates (
  template_id TEXT NOT NULL,
  version INTEGER NOT NULL,
  kind TEXT NOT NULL,                       -- MessageKind, closed set in code
  copy_json TEXT NOT NULL,                  -- TemplateCopy, by locale and channel
  published_at INTEGER,
  PRIMARY KEY (template_id, version)
) STRICT;

CREATE TABLE campaigns (
  campaign_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  segment_json TEXT NOT NULL,               -- SegmentRule
  template_id TEXT NOT NULL,
  template_version INTEGER NOT NULL,
  channel TEXT NOT NULL CHECK (channel IN ('email','sms','push')),
  state TEXT NOT NULL CHECK (state IN ('draft','scheduled','sending','sent','cancelled')),
  send_at INTEGER,
  approved_by TEXT REFERENCES people,
  audience_size INTEGER,
  FOREIGN KEY (template_id, template_version) REFERENCES templates (template_id, version)
) STRICT;

-- One row per message to one person. dedupe_key means the same message is never sent twice.
CREATE TABLE messages (
  message_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  channel TEXT NOT NULL CHECK (channel IN ('email','sms','push','in_app')),
  purpose TEXT NOT NULL CHECK (purpose IN ('service','marketing')),
  kind TEXT NOT NULL,
  dedupe_key TEXT NOT NULL UNIQUE,
  campaign_id TEXT REFERENCES campaigns,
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
  copy_json TEXT NOT NULL,                  -- LocalizedCopy
  master_file_id TEXT REFERENCES files,     -- our own copy in R2; the stream can always be rebuilt from it
  provider_ref TEXT,
  state TEXT NOT NULL CHECK (state IN ('uploading','processing','ready','failed','archived')),
  seconds INTEGER,
  access TEXT NOT NULL CHECK (access IN ('public','members','entitled','staff')),
  instructor_id TEXT REFERENCES people,
  from_session_id TEXT REFERENCES sessions,
  published_at INTEGER,
  created_at INTEGER NOT NULL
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
  service TEXT NOT NULL CHECK (service IN ('stripe','google_calendar','meta','mailchimp','resend','twilio','mindbody','arketa')),
  studio_id TEXT REFERENCES studios,
  merchant_id TEXT REFERENCES merchants,
  person_id TEXT REFERENCES people,         -- an instructor's own calendar
  outside_account TEXT,
  credentials_sealed TEXT,                  -- Sealed; never leaves the store except to an adapter
  via TEXT NOT NULL CHECK (via IN ('own_app','broker','key')),
  state TEXT NOT NULL CHECK (state IN ('connecting','working','needs_sign_in','paused','removed')),
  switches_json TEXT NOT NULL,              -- ConnectionSwitches: each write that has been turned on
  last_ok_at INTEGER,
  last_fault_json TEXT,                     -- ServiceFault, without values
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE calendar_links (
  connection_id TEXT NOT NULL REFERENCES connections,
  session_id TEXT NOT NULL REFERENCES sessions,
  outside_event TEXT NOT NULL,
  content_hash TEXT NOT NULL,
  PRIMARY KEY (connection_id, session_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE social_posts (
  social_post_id TEXT PRIMARY KEY,
  connection_id TEXT NOT NULL REFERENCES connections,
  kind TEXT NOT NULL CHECK (kind IN ('image','carousel','reel','story')),
  caption TEXT NOT NULL,
  media_json TEXT NOT NULL,                 -- list of FileId
  about_session_id TEXT REFERENCES sessions,
  state TEXT NOT NULL CHECK (state IN ('draft','approved','publishing','published','failed','uncertain','cancelled')),
  publish_at INTEGER,
  approved_by TEXT REFERENCES people,
  provider_ref TEXT,
  link TEXT,
  counts_json TEXT                          -- SocialCounts
) STRICT;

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
  model TEXT NOT NULL CHECK (model IN ('last_known_touch'))
) STRICT;

CREATE TABLE referrals (
  referral_id TEXT PRIMARY KEY,
  referrer_id TEXT NOT NULL REFERENCES people,
  friend_id TEXT UNIQUE REFERENCES people,
  code TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('invited','joined','attended','rewarded','refused')),
  reward_entitlement_id TEXT REFERENCES entitlements,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE tasks (
  task_id TEXT PRIMARY KEY,
  studio_id TEXT REFERENCES studios,
  title TEXT NOT NULL,
  about_kind TEXT,
  about_id TEXT,
  assigned_to TEXT REFERENCES people,
  due_on TEXT,
  made_by TEXT NOT NULL CHECK (made_by IN ('person','rule')),
  once_key TEXT UNIQUE,
  done_at INTEGER
) STRICT;

-- Daily numbers, rebuilt from the tables above for any day; never the only copy of a fact.
CREATE TABLE daily_measures (
  studio_id TEXT NOT NULL REFERENCES studios,
  on_day TEXT NOT NULL,
  measure TEXT NOT NULL,                    -- Measure, closed set in code
  dimension TEXT NOT NULL,                  -- '' or an id such as a service or instructor
  value INTEGER NOT NULL,
  PRIMARY KEY (studio_id, on_day, measure, dimension)
) STRICT, WITHOUT ROWID;

---------------------------------------------------------------- import
CREATE TABLE import_runs (
  import_run_id TEXT PRIMARY KEY,
  source TEXT NOT NULL CHECK (source IN ('mindbody','arketa','csv','openmind')),
  mode TEXT NOT NULL CHECK (mode IN ('rehearsal','apply','catch_up','cut_over')),
  state TEXT NOT NULL CHECK (state IN ('reading','mapping','checking','ready','applying','applied','cut_over','undone','failed')),
  mapping_version INTEGER NOT NULL,
  cursor_json TEXT NOT NULL,                -- ReadCursor for each part
  calls_used INTEGER NOT NULL,
  calls_cap INTEGER NOT NULL,
  report_file_id TEXT REFERENCES files,
  started_by TEXT NOT NULL REFERENCES people,
  started_at INTEGER NOT NULL,
  finished_at INTEGER
) STRICT;

CREATE TABLE import_rows (
  import_run_id TEXT NOT NULL REFERENCES import_runs,
  part TEXT NOT NULL,                       -- ImportPart, closed set in code
  outside_id TEXT NOT NULL,
  record_json TEXT NOT NULL,                -- ImportRecord
  record_hash TEXT NOT NULL,
  verdict TEXT NOT NULL CHECK (verdict IN ('unchecked','create','link','update','same','skip','problem')),
  problem TEXT,
  our_id TEXT,
  applied_at INTEGER,
  PRIMARY KEY (import_run_id, part, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX import_rows_verdict ON import_rows (import_run_id, verdict);

CREATE TABLE import_mappings (
  source TEXT NOT NULL,
  version INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('studio','location','room','staff','service','product','membership','tag','tender','tax')),
  outside_id TEXT NOT NULL,
  outside_name TEXT NOT NULL,
  our_id TEXT,
  decision TEXT NOT NULL CHECK (decision IN ('suggested','confirmed','create','ignore')),
  decided_by TEXT REFERENCES people,
  PRIMARY KEY (source, version, kind, outside_id)
) STRICT, WITHOUT ROWID;

-- The lasting link between an outside record and ours. A second run updates instead of duplicating.
CREATE TABLE outside_refs (
  source TEXT NOT NULL,
  part TEXT NOT NULL,
  outside_id TEXT NOT NULL,
  our_id TEXT NOT NULL,
  record_hash TEXT NOT NULL,
  first_run_id TEXT NOT NULL REFERENCES import_runs,
  PRIMARY KEY (source, part, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX outside_refs_ours ON outside_refs (our_id);

-- What happened before the move. Shown on the client's page and in reports; never in the journal.
CREATE TABLE past_visits (
  source TEXT NOT NULL,
  outside_id TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT REFERENCES studios,
  service_name TEXT NOT NULL,
  instructor_name TEXT,
  on_day TEXT NOT NULL,
  outcome TEXT NOT NULL CHECK (outcome IN ('attended','no_show','late_cancelled','cancelled','unknown')),
  PRIMARY KEY (source, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX past_visits_person ON past_visits (person_id, on_day);

CREATE TABLE past_sales (
  source TEXT NOT NULL,
  outside_id TEXT NOT NULL,
  person_id TEXT REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  on_day TEXT NOT NULL,
  description TEXT NOT NULL,
  tender TEXT NOT NULL,
  total_cents INTEGER NOT NULL,
  PRIMARY KEY (source, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX past_sales_person ON past_sales (person_id, on_day);

---------------------------------------------------------------- engine room
-- Work for the outside world, written in the same transaction as the change that needs it.
CREATE TABLE effects (
  effect_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,                       -- Effect variant name
  effect_json TEXT NOT NULL,                -- Effect
  once_key TEXT NOT NULL UNIQUE,
  repeat TEXT NOT NULL CHECK (repeat IN ('safe','never')),
  lane TEXT NOT NULL,                       -- one at a time within a lane, such as a merchant or a mailbox
  state TEXT NOT NULL CHECK (state IN ('waiting','running','done','uncertain','needs_person','failed','dropped')),
  attempt INTEGER NOT NULL DEFAULT 0,
  run_after INTEGER NOT NULL,
  give_up_at INTEGER NOT NULL,
  lease_until INTEGER,
  fault_json TEXT,                          -- ServiceFault
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX effects_due ON effects (state, run_after);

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

-- What happened, in order. Feeds live screens, rules, measures and the audit page.
CREATE TABLE events (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL,                       -- DomainEvent variant name
  studio_id TEXT,
  subject_kind TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  actor_kind TEXT NOT NULL CHECK (actor_kind IN ('person','job','webhook','import','operator')),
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

CREATE TABLE erasures (
  subject_hash TEXT PRIMARY KEY,            -- keyed hash, so a restore can erase the person again
  person_id TEXT NOT NULL,
  asked_at INTEGER NOT NULL,
  done_at INTEGER
) STRICT;

CREATE TABLE backups (
  backup_id TEXT PRIMARY KEY,
  r2_prefix TEXT NOT NULL,
  schema_version INTEGER NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('copying','checked','failed','expired')),
  manifest_sha256 TEXT,
  started_at INTEGER NOT NULL,
  finished_at INTEGER
) STRICT;

-- Rows changed while a backup is being copied, so its last step can bring the copy to one moment.
CREATE TABLE backup_changes (
  table_name TEXT NOT NULL,
  row_key TEXT NOT NULL,
  PRIMARY KEY (table_name, row_key)
) STRICT, WITHOUT ROWID;

CREATE TABLE schema_steps (
  version INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  applied_at INTEGER NOT NULL
) STRICT;
