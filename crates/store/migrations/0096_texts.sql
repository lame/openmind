-- Text messages through a studio's own account at Twilio. The keys are in `connections`.
CREATE UNIQUE INDEX one_twilio ON connections (merchant_id) WHERE service = 'twilio' AND state <> 'removed';

CREATE TABLE text_accounts (
  connection_id TEXT PRIMARY KEY REFERENCES connections,
  registration TEXT NOT NULL CHECK (registration IN ('none','waiting','approved','refused','unknown')),
  hears INTEGER NOT NULL CHECK (hears IN (0,1)),
  checked_at INTEGER NOT NULL,
  monthly_parts INTEGER NOT NULL CHECK (monthly_parts >= 0)
) STRICT, WITHOUT ROWID;

-- What was sent, without the words and without the number.
CREATE TABLE texts (
  effect_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  kind TEXT NOT NULL CHECK (kind IN ('welcome','place_offered','called_off','moved','reminder','substitute_asked')),
  month TEXT NOT NULL,
  parts INTEGER NOT NULL CHECK (parts > 0),
  state TEXT NOT NULL CHECK (state IN ('sending','sent','refused','unknown')),
  outside_id TEXT,
  at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX texts_of_month ON texts (merchant_id, month);
CREATE INDEX texts_of_person ON texts (person_id, at);
