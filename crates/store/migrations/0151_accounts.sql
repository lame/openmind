-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE TABLE sign_in_blocks (
  person_id TEXT PRIMARY KEY REFERENCES people,
  reason TEXT NOT NULL,                     -- for colleagues. The person is not told it
  blocked_by TEXT REFERENCES people,        -- NULL: not known any more, after a restore
  blocked_at INTEGER NOT NULL
) STRICT;

-- SQLite can't change a CHECK, so this table is made anew. No table points to it. What it holds is
-- copied: a company that was not set up yet still waits for its owner with the code in it.
ALTER TABLE auth_challenges RENAME TO auth_challenges_before;
CREATE TABLE auth_challenges (
  challenge_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN (
    'set_up','email_code','password','second_step','passkey_register','passkey_sign_in','outside_sign_in','connect_app','new_address')),
  subject_hash TEXT NOT NULL,
  data_json TEXT,                           -- ChallengeData. The code itself is not stored: it is worked out from the id and the root key
  attempts_left INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
) STRICT;
INSERT INTO auth_challenges (challenge_id, kind, subject_hash, data_json, attempts_left, expires_at, used_at)
  SELECT challenge_id, kind, subject_hash, data_json, attempts_left, expires_at, used_at
  FROM auth_challenges_before;
DROP TABLE auth_challenges_before;
CREATE INDEX auth_challenges_expiry ON auth_challenges (expires_at);
