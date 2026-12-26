-- Feature flags: docs/design/21-flags.md.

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
