-- Who agreed to get which messages.
CREATE TABLE consents (
  person_id TEXT NOT NULL REFERENCES people,
  channel TEXT NOT NULL CHECK (channel IN ('email','sms','push')),
  purpose TEXT NOT NULL CHECK (purpose IN ('service','marketing')),
  state TEXT NOT NULL CHECK (state IN ('granted','refused','unknown')),
  evidence TEXT NOT NULL CHECK (evidence IN ('sign_up','settings','unsubscribe_link','staff','import','provider_complaint')),
  at INTEGER NOT NULL,
  PRIMARY KEY (person_id, channel, purpose)
) STRICT, WITHOUT ROWID;

-- An email to a group of clients. It speaks for one studio, whose name and address end it.
CREATE TABLE campaigns (
  campaign_id TEXT PRIMARY KEY,
  studio_id TEXT NOT NULL REFERENCES studios,
  plan_id TEXT REFERENCES marketing_plans,
  name TEXT NOT NULL,
  audience_json TEXT NOT NULL,              -- Audience
  letters_json TEXT NOT NULL,               -- CampaignLetter by language
  state TEXT NOT NULL CHECK (state IN ('draft','scheduled','sending','sent','cancelled')),
  send_at INTEGER,
  origin TEXT,                              -- where this instance is, for the links in it
  author_id TEXT NOT NULL REFERENCES people,
  approved_by TEXT REFERENCES people,
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  CHECK (state IN ('draft','cancelled') OR (send_at IS NOT NULL AND origin IS NOT NULL AND approved_by IS NOT NULL))
) STRICT;

-- One row for each person who gets it, written when its time comes.
CREATE TABLE campaign_people (
  campaign_id TEXT NOT NULL REFERENCES campaigns,
  person_id TEXT NOT NULL REFERENCES people,
  state TEXT NOT NULL CHECK (state IN ('queued','sending','sent','skipped','failed')),
  first_sent_at INTEGER,                    -- when it was first handed over
  settled_at INTEGER,
  PRIMARY KEY (campaign_id, person_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX campaign_people_open ON campaign_people (campaign_id, state DESC, person_id) WHERE state IN ('queued','sending');
CREATE INDEX campaign_people_person ON campaign_people (person_id);
