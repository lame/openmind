-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A computer at the front desk that the studio trusts. Together with someone's PIN it opens the work
-- there. The secret is in a cookie of that browser.
CREATE TABLE desk_computers (
  desk_computer_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  name TEXT NOT NULL,
  secret_hash TEXT NOT NULL UNIQUE,
  lock_minutes INTEGER NOT NULL CHECK (lock_minutes BETWEEN 5 AND 60),
  added_by TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  used_at INTEGER NOT NULL,                 -- when someone last came in there
  wrong_since INTEGER NOT NULL DEFAULT 0,   -- the hour in which wrong PINs are counted
  wrong_tries INTEGER NOT NULL DEFAULT 0,
  shut_at INTEGER,                          -- after too many; a manager opens it again
  ended_at INTEGER
) STRICT;

CREATE TABLE desk_pins (
  person_id TEXT PRIMARY KEY REFERENCES people,
  pin_hash TEXT NOT NULL,
  set_at INTEGER NOT NULL,
  wrong_tries INTEGER NOT NULL DEFAULT 0,   -- in a row
  waits_until INTEGER
) STRICT;

-- Someone at such a computer, until they or an idle quarter of an hour lock it. It has ids like a
-- sign-in and ends with the others, but stands apart, so that nothing takes a PIN for more than it is.
CREATE TABLE desk_turns (
  auth_session_id TEXT PRIMARY KEY,
  desk_computer_id TEXT NOT NULL REFERENCES desk_computers,
  person_id TEXT NOT NULL REFERENCES people,
  token_hash TEXT NOT NULL UNIQUE,
  by_pin INTEGER NOT NULL CHECK (by_pin IN (0, 1)),  -- 0: signed in there in the usual way
  proof TEXT NOT NULL,                      -- the last one they showed
  started_at INTEGER NOT NULL,
  used_at INTEGER NOT NULL,                 -- the last touch
  full_until INTEGER NOT NULL,              -- after it, a PIN opens only the work at the desk
  strong_until INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  ended_at INTEGER
) STRICT;
CREATE INDEX desk_turns_person ON desk_turns (person_id);
CREATE INDEX desk_turns_computer ON desk_turns (desk_computer_id);
