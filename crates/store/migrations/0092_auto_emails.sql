-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A person's quiet wishes. staff_reason is seen by managers only.
CREATE TABLE message_wishes (
  person_id TEXT NOT NULL REFERENCES people,
  what TEXT NOT NULL CHECK (what IN ('no_we_miss_you','no_marketing_by_staff')),
  staff_reason TEXT,
  set_by TEXT REFERENCES people,
  at INTEGER NOT NULL,
  PRIMARY KEY (person_id, what)
) STRICT, WITHOUT ROWID;

-- Emails that send themselves: what a studio says at each occasion. No row: as it comes, and off.
CREATE TABLE auto_emails (
  studio_id TEXT NOT NULL REFERENCES studios,
  occasion TEXT NOT NULL,                   -- Occasion, closed set in code
  is_on INTEGER NOT NULL CHECK (is_on IN (0,1)),
  number INTEGER NOT NULL CHECK (number > 0), -- days or visits, by occasion
  link TEXT,
  letters_json TEXT NOT NULL,               -- AutoLetter by language
  origin TEXT,                              -- where this instance is, for the links in it
  approved_by TEXT REFERENCES people,
  version INTEGER NOT NULL,
  PRIMARY KEY (studio_id, occasion),
  CHECK (is_on = 0 OR (origin IS NOT NULL AND approved_by IS NOT NULL))
) STRICT, WITHOUT ROWID;

-- One row for each of them that went out to someone, or is about to. One that was no longer true
-- when its time came is deleted.
CREATE TABLE auto_email_people (
  auto_email_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  person_id TEXT NOT NULL REFERENCES people,
  occasion TEXT NOT NULL,
  entitlement_id TEXT REFERENCES entitlements, -- the pass it is about
  once_key TEXT NOT NULL UNIQUE,            -- the same for the same email, so nobody gets it twice
  state TEXT NOT NULL CHECK (state IN ('queued','sending','sent','failed')),
  on_day TEXT NOT NULL,                     -- when it was planned, at the studio
  first_sent_at INTEGER,                    -- when it was first handed over
  created_at INTEGER NOT NULL,
  settled_at INTEGER
) STRICT;
CREATE INDEX auto_email_people_person ON auto_email_people (person_id);
CREATE INDEX auto_email_people_sent ON auto_email_people (settled_at) WHERE state = 'sent';
