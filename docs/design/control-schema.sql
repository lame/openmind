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
  monthly_cents INTEGER NOT NULL,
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
  account_id TEXT NOT NULL REFERENCES accounts,
  hosting TEXT NOT NULL CHECK (hosting IN ('managed','self_hosted')),
  studio_code TEXT NOT NULL UNIQUE COLLATE NOCASE, -- what a client types in the app
  origin TEXT NOT NULL UNIQUE,
  script_name TEXT UNIQUE,
  bucket_name TEXT UNIQUE,
  region TEXT CHECK (region IN ('any','eu')),
  release TEXT REFERENCES releases,
  ring INTEGER NOT NULL CHECK (ring BETWEEN 0 AND 3),
  state TEXT NOT NULL CHECK (state IN ('creating','running','read_only','suspended','leaving','deleted')),
  identity_public_key TEXT NOT NULL,
  created_at INTEGER NOT NULL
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

CREATE TABLE usage_days (
  instance_id TEXT NOT NULL REFERENCES instances,
  on_day TEXT NOT NULL,
  meter TEXT NOT NULL CHECK (meter IN ('requests','emails','video_minutes_stored','video_minutes_watched','live_minutes','push','storage_mb')),
  amount INTEGER NOT NULL,
  PRIMARY KEY (instance_id, on_day, meter)
) STRICT, WITHOUT ROWID;

CREATE TABLE support_grants (
  support_grant_id TEXT PRIMARY KEY,
  instance_id TEXT NOT NULL REFERENCES instances,
  operator TEXT NOT NULL,
  reason TEXT NOT NULL,
  granted_by_owner_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) STRICT;

CREATE TABLE operator_audit (
  audit_id INTEGER PRIMARY KEY AUTOINCREMENT,
  operator TEXT NOT NULL,
  action TEXT NOT NULL,
  instance_id TEXT,
  at INTEGER NOT NULL
) STRICT;
