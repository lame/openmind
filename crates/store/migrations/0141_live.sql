-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Webinars and meetings, each in a live room on our own page.
CREATE TABLE live_events (
  live_event_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  kind TEXT NOT NULL CHECK (kind IN ('webinar','meeting')),
  copy_json TEXT NOT NULL,                  -- LocalizedCopy
  language TEXT NOT NULL,                   -- the host speaks it
  starts_at INTEGER NOT NULL,
  ends_at INTEGER NOT NULL,
  at_once INTEGER NOT NULL CHECK (at_once IN (0,1)), -- it began when it was made
  seats INTEGER CHECK (seats > 0),          -- of a webinar
  host_id TEXT REFERENCES people,
  elsewhere TEXT,                           -- every link leads there instead
  gift_json TEXT,                           -- LiveGift, for guests who stay long enough
  origin TEXT NOT NULL,                     -- our own address, for the links in emails
  made_by TEXT NOT NULL REFERENCES people,
  stopped_at INTEGER,                       -- called off, or ended for everyone
  place_ref TEXT,                           -- where the room is at the service. NULL: none yet
  room_ref TEXT,
  host_seen_at INTEGER,
  guest_seen_at INTEGER,                    -- when one was let in last
  closed_at INTEGER,
  counted_at INTEGER,                       -- who came is known to the end
  hour_from INTEGER,                        -- entries through the one link of a meeting since then
  hour_entries INTEGER NOT NULL DEFAULT 0,
  invites INTEGER NOT NULL DEFAULT 0,
  troubles_json TEXT NOT NULL DEFAULT '{}', -- how often something went wrong, by its kind
  totals_json TEXT,                         -- the numbers, which stay when the guests are forgotten
  forgotten_at INTEGER,
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  CHECK (ends_at > starts_at),
  CHECK ((kind = 'webinar') = (seats IS NOT NULL)),
  CHECK ((place_ref IS NULL) = (room_ref IS NULL))
) STRICT;
CREATE INDEX live_events_day ON live_events (studio_id, starts_at);

-- Those who signed up for a webinar. Deleted 90 days after it.
CREATE TABLE live_guests (
  live_guest_id TEXT PRIMARY KEY,
  live_event_id TEXT NOT NULL REFERENCES live_events,
  person_id TEXT REFERENCES people,         -- once the mailbox turned out to be theirs
  given_name TEXT NOT NULL,
  family_name TEXT NOT NULL,
  email TEXT NOT NULL,
  language TEXT NOT NULL,
  news_at INTEGER,                          -- a yes to news by email, and the words they agreed to
  news_words TEXT,
  signed_up_at INTEGER NOT NULL,
  link_sent_at INTEGER NOT NULL,
  links_sent INTEGER NOT NULL,              -- how often, by signing up
  stopped_at INTEGER,                       -- cannot come: no more emails, and the seat is free
  opened_at INTEGER,
  minutes INTEGER,
  claim TEXT CHECK (claim IN ('asked','given','too_short','not_new','had_one')),
  claimed_at INTEGER,
  UNIQUE (live_event_id, email),
  CHECK ((news_at IS NULL) = (news_words IS NULL))
) STRICT;
CREATE INDEX live_guests_person ON live_guests (person_id) WHERE person_id IS NOT NULL;

-- Whoever got something for coming to a webinar, long after the list of its guests is gone.
CREATE TABLE live_gifts (
  person_id TEXT NOT NULL REFERENCES people,
  mailbox_hash TEXT NOT NULL,               -- keyed. Someone with two addresses of one mailbox is one
  given_at INTEGER NOT NULL,
  PRIMARY KEY (person_id, mailbox_hash)
) STRICT;
