CREATE TABLE site_sessions (
  site_session_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  person_id TEXT NOT NULL REFERENCES people,
  origin TEXT NOT NULL,
  renewal_number INTEGER,                   -- of the newest cookie, which we signed. The one before works for a minute more, for a second tab. NULL: kept in the tab only
  renewed_at INTEGER,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
) STRICT;
CREATE INDEX site_sessions_person ON site_sessions (person_id);

CREATE TABLE site_challenges (
  challenge_id TEXT PRIMARY KEY,
  site_id TEXT NOT NULL REFERENCES sites,
  origin TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('email_code','grant','saved_card')),
  subject_hash TEXT NOT NULL,               -- of the address; for a grant, of its code
  address_sealed TEXT,                      -- a code to sign in: where it goes
  language TEXT,
  person_id TEXT REFERENCES people,         -- a grant: who signed in on the hosted page. A saved card: the buyer
  order_id TEXT REFERENCES orders,          -- a saved card: the one order the code is for. Its newest row counts
  opened_hash TEXT,                         -- a saved card: of the secret that the right code gave. Such a row stays until its order ends
  created_at INTEGER NOT NULL,              -- the newest of an order counts. Rows stay for a day, to count them
  verifier_challenge TEXT,                  -- a grant: PKCE S256
  attempts_left INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER,
  CHECK ((kind = 'grant') = (verifier_challenge IS NOT NULL)),
  CHECK ((kind = 'saved_card') = (order_id IS NOT NULL)),
  CHECK ((kind = 'email_code') = (person_id IS NULL)),
  CHECK ((kind = 'email_code') = (address_sealed IS NOT NULL))
) STRICT;
CREATE INDEX site_challenges_expiry ON site_challenges (expires_at);
CREATE INDEX site_challenges_order ON site_challenges (order_id) WHERE order_id IS NOT NULL;
