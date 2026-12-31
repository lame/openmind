-- What the managed service will need beyond its real tables, which are the migrations in
-- crates/cloud/migrations. This file loads after them, in the same SQLite database. Nothing uses it yet.
-- Like them, it never holds a studio's clients, bookings or money.
PRAGMA foreign_keys = ON;

-- Beside each instance.
CREATE TABLE instance_identities (
  instance_id TEXT PRIMARY KEY REFERENCES instances,
  studio_code TEXT NOT NULL UNIQUE COLLATE NOCASE, -- what a client types in the app
  region TEXT CHECK (region IN ('any','eu')),
  identity_public_key TEXT NOT NULL UNIQUE, -- ML-DSA-87: checks what the instance signs
  sealing_public_key TEXT NOT NULL UNIQUE   -- ML-KEM-1024: seals what only the instance may read
) STRICT;

CREATE TABLE plans (
  plan_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  terms_json TEXT NOT NULL,                 -- PlanTerms: what the plan charges, as data
  limits_json TEXT NOT NULL,                -- PlanLimits
  on_sale INTEGER NOT NULL CHECK (on_sale IN (0,1))
) STRICT;

CREATE TABLE subscriptions (
  subscription_id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts,
  plan_id TEXT NOT NULL REFERENCES plans,
  provider_ref TEXT NOT NULL UNIQUE,
  state TEXT NOT NULL CHECK (state IN ('trial','active','past_due','ended')),
  renews_on TEXT,
  ends_on TEXT
) STRICT;

-- The share an account agreed to, from a day on. A payment uses the rate of the moment it was made,
-- so a repeated request always gives the same fee. A rise needs 60 days' notice.
CREATE TABLE fee_rates (
  account_id TEXT NOT NULL REFERENCES accounts,
  from_at INTEGER NOT NULL,
  fee_bps INTEGER NOT NULL CHECK (fee_bps BETWEEN 0 AND 500),
  told_at INTEGER NOT NULL,
  PRIMARY KEY (account_id, from_at),
  CHECK (from_at >= told_at)                -- never changes the rate of a payment already made
) STRICT, WITHOUT ROWID;

-- The studio's own Stripe account, connected to our platform. The payment relay uses no other.
CREATE TABLE connected_accounts (
  connected_account_id TEXT PRIMARY KEY,
  provider_account TEXT NOT NULL,
  instance_id TEXT NOT NULL REFERENCES instances,
  merchant_id TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('connecting','working','limited','disconnected')),
  created_at INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX one_instance ON connected_accounts (provider_account) WHERE state <> 'disconnected';
CREATE UNIQUE INDEX one_account ON connected_accounts (instance_id, merchant_id) WHERE state <> 'disconnected';

-- What the payment relay did. No person, no card, no text.
CREATE TABLE payment_relay_calls (
  call_id TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  ask TEXT NOT NULL,                        -- StripeAsk variant name
  provider_ref TEXT,
  fee_cents INTEGER,
  status INTEGER,
  at INTEGER NOT NULL
) STRICT;

CREATE TABLE domains (
  hostname TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  provider_ref TEXT UNIQUE,
  state TEXT NOT NULL CHECK (state IN ('waiting_for_dns','active','failed','removed'))
) STRICT;

-- The providers' real bills, to compare with the meters each month.
CREATE TABLE provider_bills (
  provider TEXT NOT NULL,
  month TEXT NOT NULL,
  line TEXT NOT NULL,
  meter TEXT,                               -- NULL: a fixed cost
  amount_cents INTEGER NOT NULL,
  PRIMARY KEY (provider, month, line)
) STRICT, WITHOUT ROWID;

-- The relay's own data.
CREATE TABLE relay_devices (
  handle_hash TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  platform TEXT NOT NULL CHECK (platform IN ('ios','android','web')),
  push_token_sealed TEXT NOT NULL,
  seen_at INTEGER NOT NULL,
  dead_at INTEGER
) STRICT;
CREATE INDEX relay_devices_instance ON relay_devices (instance_id);

-- Which video, room or sending domain in our account belongs to which instance.
CREATE TABLE relay_resources (
  kind TEXT NOT NULL CHECK (kind IN ('video','live_input','room','sending_domain')),
  outside_id TEXT NOT NULL,
  instance_id TEXT NOT NULL REFERENCES instances,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (kind, outside_id)
) STRICT, WITHOUT ROWID;

-- A sign-in with Google or Meta that is under way. No token is kept here.
CREATE TABLE broker_sign_ins (
  state_hash TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  service TEXT NOT NULL,
  expires_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
