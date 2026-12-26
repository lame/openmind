-- Short links and A/B tests: docs/design/14-marketing-hub.md.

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
