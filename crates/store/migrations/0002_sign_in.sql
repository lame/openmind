-- How people are reached, what they may do, and how they sign in.
-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- An address can be shared by a family; only one person can sign in with it.
CREATE TABLE contact_points (
  contact_point_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  kind TEXT NOT NULL CHECK (kind IN ('email','phone')),
  value TEXT NOT NULL,                      -- normalised: lower-case email or E.164
  sign_in INTEGER NOT NULL DEFAULT 0 CHECK (sign_in IN (0,1)),
  is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0,1)),
  verified_at INTEGER,
  UNIQUE (person_id, kind, value)
) STRICT;

CREATE UNIQUE INDEX contact_sign_in ON contact_points (kind, value) WHERE sign_in = 1;

CREATE UNIQUE INDEX contact_primary ON contact_points (person_id, kind) WHERE is_primary = 1;

CREATE INDEX contact_value ON contact_points (kind, value);

CREATE TABLE guardianships (
  guardian_id TEXT NOT NULL REFERENCES people,
  dependent_id TEXT NOT NULL REFERENCES people,
  can_book INTEGER NOT NULL CHECK (can_book IN (0,1)),
  can_pay INTEGER NOT NULL CHECK (can_pay IN (0,1)),
  PRIMARY KEY (guardian_id, dependent_id),
  CHECK (guardian_id <> dependent_id)
) STRICT, WITHOUT ROWID;

-- A role the company made itself, with the permissions it chose, such as "Weekend desk".
CREATE TABLE custom_roles (
  custom_role_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  permissions_json TEXT NOT NULL,           -- list of Permission; never one that is only for owners and admins
  version INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;
CREATE UNIQUE INDEX custom_role_names ON custom_roles (name COLLATE NOCASE) WHERE archived_at IS NULL;

-- A role is held in one scope: the whole company or one studio.
CREATE TABLE role_grants (
  role_grant_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  role TEXT NOT NULL CHECK (role IN ('owner','admin','manager','front_desk','instructor','bookkeeper','marketer','custom')),
  custom_role_id TEXT REFERENCES custom_roles,
  studio_id TEXT REFERENCES studios,        -- NULL: the whole company
  granted_by TEXT REFERENCES people,
  granted_at INTEGER NOT NULL,
  revoked_at INTEGER,
  CHECK (role NOT IN ('owner','admin') OR studio_id IS NULL),
  CHECK ((role = 'custom') = (custom_role_id IS NOT NULL))
) STRICT;

CREATE UNIQUE INDEX role_once ON role_grants (person_id, role, coalesce(custom_role_id, ''), coalesce(studio_id, '')) WHERE revoked_at IS NULL;

CREATE TABLE auth_challenges (
  challenge_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN (
    'set_up','email_code','password','second_step','passkey_register','passkey_sign_in','outside_sign_in')),
  subject_hash TEXT NOT NULL,
  data_json TEXT,                           -- ChallengeData. The code itself is not stored: it is worked out from the id and the root key
  attempts_left INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
) STRICT;

CREATE INDEX auth_challenges_expiry ON auth_challenges (expires_at);

CREATE TABLE passwords (
  person_id TEXT PRIMARY KEY REFERENCES people,
  hash TEXT NOT NULL,                       -- Argon2id with its cost and salt
  changed_at INTEGER NOT NULL
) STRICT;

CREATE TABLE passkeys (
  credential_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  public_key TEXT NOT NULL,
  sign_count INTEGER NOT NULL,
  label TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER
) STRICT;
CREATE INDEX passkeys_person ON passkeys (person_id);

CREATE TABLE sign_in_providers (           -- other services that people may sign in with
  provider TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  secret_sealed TEXT NOT NULL,
  changed_at INTEGER NOT NULL
) STRICT;

CREATE TABLE outside_identities (          -- who someone is at another service
  provider TEXT NOT NULL,
  subject TEXT NOT NULL,
  person_id TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (provider, subject)
) STRICT;
CREATE INDEX outside_identities_person ON outside_identities (person_id);

CREATE TABLE authenticators (              -- six digits from an app
  person_id TEXT PRIMARY KEY REFERENCES people,
  secret_sealed TEXT NOT NULL,
  last_step INTEGER NOT NULL,               -- a code works once
  confirmed_at INTEGER
) STRICT;

-- For someone whose phone is lost. Each works once.
CREATE TABLE recovery_codes (
  person_id TEXT NOT NULL REFERENCES people,
  code_hash TEXT NOT NULL,
  used_at INTEGER,
  PRIMARY KEY (person_id, code_hash)
) STRICT, WITHOUT ROWID;

CREATE TABLE auth_sessions (
  auth_session_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  token_hash TEXT NOT NULL UNIQUE,
  client TEXT NOT NULL CHECK (client IN ('web','ios','android','api')),
  strength TEXT NOT NULL CHECK (strength IN (
    'email_code','password','outside','passkey','authenticator','recovery_code')),
  created_at INTEGER NOT NULL,
  strong_until INTEGER,
  last_seen_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;

CREATE INDEX auth_sessions_person ON auth_sessions (person_id);
