-- Openmind Cloud control database (D1). Only the managed service has it. It never holds a studio's
-- clients, bookings or money: only who our customers are and what runs where.
PRAGMA foreign_keys = ON;

CREATE TABLE accounts (
  account_id TEXT PRIMARY KEY,
  company_name TEXT NOT NULL,
  owner_email TEXT NOT NULL COLLATE NOCASE UNIQUE,
  billing_customer TEXT UNIQUE,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE plans (
  plan_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  minimum_cents INTEGER NOT NULL CHECK (minimum_cents >= 0),
  fixed_share_cents INTEGER NOT NULL CHECK (fixed_share_cents >= 0),
  margin_bps INTEGER NOT NULL CHECK (margin_bps BETWEEN 0 AND 10000), -- on top of cost; 3000 is 30%
  fee_bps INTEGER NOT NULL CHECK (fee_bps BETWEEN 0 AND 500), -- share of card and bank sales; 0 by default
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

CREATE TABLE releases (
  release TEXT PRIMARY KEY,
  schema_version INTEGER NOT NULL,
  manifest_sha256 TEXT NOT NULL,
  signature TEXT NOT NULL,
  channel TEXT NOT NULL CHECK (channel IN ('canary','stable','withdrawn')),
  published_at INTEGER NOT NULL
) STRICT;

CREATE TABLE instances (
  instance_id TEXT PRIMARY KEY,
  account_id TEXT REFERENCES accounts,      -- NULL: a self-hosted instance that only uses the relay
  hosting TEXT NOT NULL CHECK (hosting IN ('managed','self_hosted')),
  studio_code TEXT NOT NULL UNIQUE COLLATE NOCASE, -- what a client types in the app
  display_name TEXT NOT NULL,
  origin TEXT NOT NULL UNIQUE,
  script_name TEXT UNIQUE,
  bucket_name TEXT UNIQUE,
  region TEXT CHECK (region IN ('any','eu')),
  release TEXT REFERENCES releases,
  ring INTEGER NOT NULL CHECK (ring BETWEEN 0 AND 3),
  state TEXT NOT NULL CHECK (state IN ('creating','running','read_only','suspended','leaving','deleted')),
  identity_public_key TEXT NOT NULL UNIQUE,
  created_at INTEGER NOT NULL,
  CHECK (hosting = 'self_hosted' OR (account_id IS NOT NULL AND script_name IS NOT NULL AND bucket_name IS NOT NULL))
) STRICT;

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

CREATE TABLE operations (
  operation_id TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  kind TEXT NOT NULL CHECK (kind IN ('create','upgrade','roll_back','suspend','resume','export','restore','delete')),
  step TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('waiting','running','done','failed','needs_person')),
  attempt INTEGER NOT NULL,
  fault_json TEXT,
  started_at INTEGER NOT NULL,
  finished_at INTEGER
) STRICT;
CREATE UNIQUE INDEX one_operation ON operations (instance_id) WHERE state IN ('waiting','running');

-- What one unit costs us, from a day on. Millionths of a dollar for each 1,000 units.
CREATE TABLE unit_costs (
  meter TEXT NOT NULL,
  from_on TEXT NOT NULL,
  micros_per_thousand INTEGER NOT NULL CHECK (micros_per_thousand >= 0),
  source TEXT NOT NULL,                     -- the provider's price page
  PRIMARY KEY (meter, from_on)
) STRICT, WITHOUT ROWID;

-- The providers' real bills, to compare with the meters each month.
CREATE TABLE provider_bills (
  provider TEXT NOT NULL,
  month TEXT NOT NULL,
  line TEXT NOT NULL,
  meter TEXT,                               -- NULL: a fixed cost
  amount_cents INTEGER NOT NULL,
  PRIMARY KEY (provider, month, line)
) STRICT, WITHOUT ROWID;

CREATE TABLE invoices (
  invoice_id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts,
  month TEXT NOT NULL,
  part INTEGER NOT NULL CHECK (part > 0),   -- 2 and up: large use paid before the month ended
  cost_cents INTEGER NOT NULL CHECK (cost_cents >= 0),
  amount_cents INTEGER NOT NULL CHECK (amount_cents >= cost_cents), -- never below cost
  lines_json TEXT NOT NULL,                 -- list of InvoiceLine: meter, amount, unit cost, margin
  provider_ref TEXT UNIQUE,
  state TEXT NOT NULL CHECK (state IN ('draft','held','sent','paid','failed','void')),
  UNIQUE (account_id, month, part)
) STRICT;

CREATE TABLE usage_days (
  instance_id TEXT NOT NULL REFERENCES instances,
  on_day TEXT NOT NULL,
  meter TEXT NOT NULL CHECK (meter IN ('requests','emails','video_minutes_stored','video_minutes_watched','live_minutes','push','file_mb','database_mb','rows_read','rows_written','object_seconds','cpu_ms','hostnames','sms')),
  amount INTEGER NOT NULL,
  PRIMARY KEY (instance_id, on_day, meter)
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

CREATE TABLE operator_audit (
  audit_id INTEGER PRIMARY KEY AUTOINCREMENT,
  operator TEXT NOT NULL,
  action TEXT NOT NULL,
  instance_id TEXT,
  at INTEGER NOT NULL
) STRICT;
