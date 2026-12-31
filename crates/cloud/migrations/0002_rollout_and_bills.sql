ALTER TABLE accounts ADD COLUMN is_ours INTEGER NOT NULL DEFAULT 0 CHECK (is_ours IN (0,1));
ALTER TABLE accounts ADD COLUMN standing TEXT CHECK (standing IS NULL OR standing IN ('paid','reminded','read_only','suspended','may_be_deleted'));
ALTER TABLE instances ADD COLUMN door_by TEXT NOT NULL DEFAULT 'operator' CHECK (door_by IN ('operator','payment'));
ALTER TABLE instances ADD COLUMN door_asked TEXT NOT NULL DEFAULT 'open' CHECK (door_asked IN ('open','read_only','closed'));
ALTER TABLE operations ADD COLUMN last_fault TEXT;

CREATE TABLE rollouts (
  release TEXT PRIMARY KEY REFERENCES releases,
  ring INTEGER NOT NULL CHECK (ring BETWEEN 0 AND 3),
  state TEXT NOT NULL CHECK (state IN ('running','stopped','done')),
  begun_at INTEGER NOT NULL,
  counts_from INTEGER NOT NULL,                       -- failed operations from here on count
  ended_at INTEGER,
  CHECK ((state = 'done') = (ended_at IS NOT NULL))
) STRICT;
CREATE UNIQUE INDEX one_rollout ON rollouts ((1)) WHERE state IN ('running','stopped');

-- `is_well` is 1 while the instance counts as well: one troubled look in a row is remembered in
-- `ill_since` but is not yet ill; two looks in a row set `is_well` to 0.
CREATE TABLE health (
  instance_id TEXT PRIMARY KEY REFERENCES instances,
  looked_at INTEGER NOT NULL,
  is_well INTEGER NOT NULL CHECK (is_well IN (0,1)),
  release TEXT,
  trouble TEXT CHECK (trouble IS NULL OR trouble IN ('no_answer','database_refused','no_root_key','other_release','backup_old','root_key_not_named','no_sealed_key')),
  ill_since INTEGER,
  set_up_seen_at INTEGER,
  CHECK ((trouble IS NULL) = (ill_since IS NULL))
) STRICT;

CREATE TABLE usage_days (
  instance_id TEXT NOT NULL REFERENCES instances,
  on_day TEXT NOT NULL CHECK (on_day GLOB '????-??-??'),
  meter TEXT NOT NULL CHECK (meter IN (
    'requests','emails','video_minutes_stored','video_minutes_watched','live_minutes','push',
    'file_mb','database_mb','rows_read','rows_written','object_seconds','cpu_ms','hostnames','sms')),
  amount INTEGER NOT NULL CHECK (amount >= 0),
  PRIMARY KEY (instance_id, on_day, meter)
) STRICT;

CREATE TABLE rates (
  kind TEXT NOT NULL CHECK (kind IN ('price','cost')),
  meter TEXT NOT NULL CHECK (meter IN (
    'requests','emails','video_minutes_stored','video_minutes_watched','live_minutes','push',
    'file_mb','database_mb','rows_read','rows_written','object_seconds','cpu_ms','hostnames','sms')),
  from_on TEXT NOT NULL CHECK (from_on GLOB '????-??-??'),
  micros_per_thousand INTEGER NOT NULL CHECK (micros_per_thousand >= 0),
  PRIMARY KEY (kind, meter, from_on)
) STRICT;

CREATE TABLE monthly (
  from_on TEXT PRIMARY KEY CHECK (from_on GLOB '????-??-??'),
  amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0)
) STRICT;

CREATE TABLE invoices (
  invoice_id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts,
  month TEXT NOT NULL CHECK (month GLOB '????-??'),
  state TEXT NOT NULL CHECK (state IN ('draft','held','sent','paid','void')),
  cost_cents INTEGER NOT NULL CHECK (cost_cents >= 0),
  total_cents INTEGER NOT NULL CHECK (total_cents >= 0),
  lines_json TEXT NOT NULL,
  made_at INTEGER NOT NULL,
  due_on TEXT CHECK (due_on IS NULL OR due_on GLOB '????-??-??')
) STRICT;
CREATE UNIQUE INDEX one_invoice ON invoices (account_id, month) WHERE state <> 'void';
CREATE INDEX invoices_month ON invoices (month);

CREATE TABLE notices (
  account_id TEXT NOT NULL REFERENCES accounts,
  invoice_id TEXT NOT NULL REFERENCES invoices,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX notices_account ON notices (account_id);

CREATE TABLE sweep_days (
  name TEXT PRIMARY KEY,
  on_day TEXT NOT NULL CHECK (on_day GLOB '????-??-??')
) STRICT;

CREATE TABLE rollout_left_out (
  release TEXT NOT NULL REFERENCES releases,
  instance_id TEXT NOT NULL REFERENCES instances,
  PRIMARY KEY (release, instance_id)
) STRICT;

CREATE TABLE sealed_keys (
  instance_id TEXT NOT NULL REFERENCES instances,
  root_key TEXT NOT NULL,                  -- its name
  offline_key TEXT NOT NULL,               -- the name of the key that opens it
  sealed TEXT NOT NULL,
  made_at INTEGER NOT NULL,
  seen_at INTEGER,                         -- when the instance last said that it has this key
  PRIMARY KEY (instance_id, root_key)
) STRICT;
