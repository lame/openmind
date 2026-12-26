-- Programs that act for a person, and what they propose.
CREATE TABLE api_clients (
  api_client_id TEXT PRIMARY KEY,           -- for a published client: the address of its metadata
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('metadata_document','registered','key')),
  redirects_json TEXT NOT NULL,             -- list of addresses it may send a person back to
  created_by TEXT NOT NULL REFERENCES people,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;

-- What one person let one program do. Never more than the person may do themselves.
CREATE TABLE api_grants (
  api_grant_id TEXT PRIMARY KEY,
  api_client_id TEXT NOT NULL REFERENCES api_clients,
  person_id TEXT NOT NULL REFERENCES people,
  scopes_json TEXT NOT NULL,                -- list of ApiScope
  refresh_number INTEGER NOT NULL,          -- which refresh token is the current one; 0: not connected yet
  refreshed_at INTEGER,
  granted_at INTEGER NOT NULL,
  last_used_at INTEGER,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;
CREATE INDEX api_grants_person ON api_grants (person_id);

CREATE TABLE api_tokens (
  token_hash TEXT PRIMARY KEY,
  api_grant_id TEXT NOT NULL REFERENCES api_grants,
  resource TEXT NOT NULL,
  expires_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE auth_codes (
  code_hash TEXT PRIMARY KEY,
  api_grant_id TEXT NOT NULL REFERENCES api_grants,
  challenge TEXT NOT NULL,                  -- PKCE S256
  redirect TEXT NOT NULL,
  resource TEXT NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
) STRICT, WITHOUT ROWID;

-- A set of changes proposed together. It is looked at, then applied whole or not at all. An open one
-- past its time counts as expired.
CREATE TABLE change_sets (
  change_set_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  api_grant_id TEXT REFERENCES api_grants,
  person_id TEXT NOT NULL REFERENCES people,
  changes_json TEXT NOT NULL,               -- list of ProposedChange, at most 50
  previews_json TEXT NOT NULL,              -- list of ChangePreview: what they did when last tried
  needs_person INTEGER NOT NULL CHECK (needs_person IN (0,1)),
  state TEXT NOT NULL CHECK (state IN ('open','applied','refused')),
  decided_by TEXT REFERENCES people,
  decided_at INTEGER,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  CHECK ((state = 'open') = (decided_at IS NULL))
) STRICT;
CREATE INDEX change_sets_time ON change_sets (created_at);
