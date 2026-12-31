-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What the page behind an email that sends itself gives its reader, as a studio wants it.
CREATE TABLE auto_email_offers (
  studio_id TEXT NOT NULL,
  occasion TEXT NOT NULL,
  product_id TEXT REFERENCES products,      -- a visit or a pack for nothing
  more_days INTEGER CHECK (more_days > 0),  -- by so many days the pass lasts longer
  PRIMARY KEY (studio_id, occasion),
  FOREIGN KEY (studio_id, occasion) REFERENCES auto_emails,
  CHECK ((product_id IS NULL) <> (more_days IS NULL))
) STRICT, WITHOUT ROWID;

-- What one email offered when it went out. A later change of the settings takes nothing back.
CREATE TABLE auto_email_promises (
  auto_email_id TEXT PRIMARY KEY REFERENCES auto_email_people,
  product_id TEXT REFERENCES products,
  more_days INTEGER CHECK (more_days > 0),
  taken_at INTEGER,
  CHECK ((product_id IS NULL) <> (more_days IS NULL))
) STRICT, WITHOUT ROWID;

-- What someone answered to one email, in the words of the company's own language at that time.
CREATE TABLE auto_email_answers (
  auto_email_id TEXT PRIMARY KEY REFERENCES auto_email_people,
  answer TEXT NOT NULL,
  note TEXT,
  at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
