-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE TABLE openid_codes (
  code_hash TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  person_id TEXT NOT NULL REFERENCES people,
  callback TEXT NOT NULL,                   -- where the person was sent back to
  scopes_json TEXT NOT NULL,                -- OpenIdScope[]
  nonce TEXT,                               -- made by the website, and given back in the ID token
  verifier_challenge TEXT,                  -- PKCE S256
  signed_in_at INTEGER NOT NULL,            -- when the person last showed us who they are
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,              -- of the code. The row stays as long as what it began
  used_at INTEGER,
  site_session_id TEXT REFERENCES site_sessions, -- what it began. NULL: nothing yet, or it was called off
  CHECK (nonce IS NOT NULL OR verifier_challenge IS NOT NULL)
) STRICT, WITHOUT ROWID;
CREATE INDEX openid_codes_person ON openid_codes (person_id);
CREATE UNIQUE INDEX openid_codes_session ON openid_codes (site_session_id) WHERE site_session_id IS NOT NULL;
CREATE INDEX openid_codes_expiry ON openid_codes (expires_at);
