-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE TABLE connections (
  connection_id TEXT PRIMARY KEY,
  service TEXT NOT NULL CHECK (service IN ('stripe','google_calendar','google_business','meta','threads','tiktok','youtube','pinterest','linkedin','mailchimp','cloudflare_email','resend','twilio','realtimekit','cloudflare_stream','mindbody','arketa')),
  studio_id TEXT REFERENCES studios,
  merchant_id TEXT REFERENCES merchants,
  person_id TEXT REFERENCES people,         -- an instructor's own calendar
  outside_account TEXT,
  credentials_sealed TEXT,                  -- Sealed; never leaves the store except to an adapter
  via TEXT NOT NULL CHECK (via IN ('own_app','broker','key','platform')),
  state TEXT NOT NULL CHECK (state IN ('connecting','working','needs_sign_in','paused','removed')),
  switches_json TEXT NOT NULL,              -- ConnectionSwitches: each write that has been turned on
  last_ok_at INTEGER,
  last_fault_json TEXT,                     -- ServiceFault, without values
  created_at INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX one_stripe ON connections (merchant_id) WHERE service = 'stripe' AND state <> 'removed';
