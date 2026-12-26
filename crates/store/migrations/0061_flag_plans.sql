-- Changes to flags that wait for a time or a second person, and addresses that turn one on or off:
-- docs/design/21-flags.md.

-- The flags whose live setting only changes with a second person.
CREATE TABLE flag_two_people (
  flag_key TEXT PRIMARY KEY REFERENCES flags
) STRICT, WITHOUT ROWID;

CREATE TABLE flag_plans (
  flag_plan_id TEXT PRIMARY KEY,
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  steps_json TEXT NOT NULL,                 -- list of FlagStep
  variations_json TEXT NOT NULL,            -- as they were when it was planned
  note TEXT NOT NULL,
  due_at INTEGER,                           -- empty for as soon as it is approved
  state TEXT NOT NULL CHECK (state IN ('asked','planned','done','failed','cancelled')),
  made_by TEXT NOT NULL REFERENCES people,
  made_at INTEGER NOT NULL,
  decided_by TEXT REFERENCES people,        -- who approved or cancelled it
  ended_at INTEGER                          -- when it was done, failed or was cancelled
) STRICT;
CREATE INDEX flag_plans_waiting ON flag_plans (due_at) WHERE state = 'planned';
CREATE INDEX flag_plans_of ON flag_plans (flag_key, made_at);

-- Another service turns a flag on or off by calling an address that holds a secret.
CREATE TABLE flag_triggers (
  flag_trigger_id TEXT PRIMARY KEY,
  flag_key TEXT NOT NULL REFERENCES flags,
  environment TEXT NOT NULL CHECK (environment IN ('live','test')),
  turns_on INTEGER NOT NULL CHECK (turns_on IN (0,1)),
  token_hash TEXT NOT NULL UNIQUE,
  made_by TEXT NOT NULL REFERENCES people,
  made_at INTEGER NOT NULL,
  used_at INTEGER,
  uses INTEGER NOT NULL,
  ended_at INTEGER                          -- it does nothing any more, but the history names it
) STRICT;
CREATE INDEX flag_triggers_of ON flag_triggers (flag_key);
