-- The first tables: who the company is, who the people are, and the engine that runs work.
-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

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
