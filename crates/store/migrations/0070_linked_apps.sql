-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.
-- SQLite can't change a CHECK, so two tables are made anew.

-- Nothing in it is of use for more than minutes, and no table points to it.
DROP TABLE auth_challenges;
CREATE TABLE auth_challenges (
  challenge_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN (
    'set_up','email_code','password','second_step','passkey_register','passkey_sign_in','outside_sign_in','connect_app')),
  subject_hash TEXT NOT NULL,
  data_json TEXT,                           -- ChallengeData. The code itself is not stored: it is worked out from the id and the root key
  attempts_left INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
) STRICT;
CREATE INDEX auth_challenges_expiry ON auth_challenges (expires_at);

-- What points to a connection may point to nothing until the rows are back.
PRAGMA defer_foreign_keys = ON;
CREATE TABLE connections_before AS SELECT * FROM connections;
DROP TABLE connections;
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
-- The whole company has one of each app that is connected on the page for it.
CREATE UNIQUE INDEX one_link ON connections (service)
  WHERE service IN ('google_calendar','google_drive','mailchimp','quickbooks','zoom') AND person_id IS NULL AND state <> 'removed';
INSERT INTO connections (connection_id, service, studio_id, merchant_id, person_id, outside_account,
    credentials_sealed, via, state, switches_json, last_ok_at, last_fault_json, created_at)
  SELECT connection_id, service, studio_id, merchant_id, person_id, outside_account,
    credentials_sealed, via, state, switches_json, last_ok_at, last_fault_json, created_at
  FROM connections_before ORDER BY rowid;
DROP TABLE connections_before;

CREATE TABLE calendar_links (
  connection_id TEXT NOT NULL REFERENCES connections,
  session_id TEXT NOT NULL,                 -- no reference: a session that is gone still has to be taken out there
  outside_event TEXT NOT NULL,
  content_hash TEXT NOT NULL,
  ends_at INTEGER NOT NULL,                 -- as it was sent. What is over stays there
  refused_at INTEGER,                       -- this content was not taken. It is tried again hours later
  PRIMARY KEY (connection_id, session_id)
) STRICT, WITHOUT ROWID;
