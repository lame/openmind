-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The lines of a merchant that changes over one line at a time. Without rows, all of it goes with
-- the state of the merchant.
CREATE TABLE merchant_lines (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  line TEXT NOT NULL CHECK (line IN ('workshops','private_sessions','classes')),
  live_from_at INTEGER,                     -- since when it runs here. NULL: it follows the old system
  signed_json TEXT,                         -- SignedOff: what a person signed when it changed over
  PRIMARY KEY (merchant_id, line)
) STRICT, WITHOUT ROWID;

-- Since when the thing of a row is ours, because its line changed over. No later reading touches it.
ALTER TABLE import_rows ADD COLUMN ours_since INTEGER;

-- What an import made and the old system still keeps, by its id here: it is not in the books, and
-- pays for nothing.
CREATE VIEW followed AS
SELECT our_id FROM import_rows JOIN imports USING (import_id)
WHERE our_id IS NOT NULL AND made = 1 AND ours_since IS NULL AND state IN ('open','applied');
