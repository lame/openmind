-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What a person wrote down that the books cannot know by themselves, such as rent. Its journal entry
-- says when it counts.
CREATE TABLE expenses (
  expense_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT REFERENCES studios,
  on_day TEXT NOT NULL,                     -- when it was paid; the books have a later day if the month was closed
  kind TEXT NOT NULL CHECK (kind IN ('rent','utilities','supplies','marketing','software','insurance','wages','tax','other','sales_tax','tips')),
  payee TEXT NOT NULL CHECK (payee <> ''),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  paid_from TEXT NOT NULL CHECK (paid_from IN ('bank','drawer')),
  note TEXT,
  added_by TEXT NOT NULL REFERENCES people,
  added_at INTEGER NOT NULL,
  removed_by TEXT REFERENCES people,
  removed_at INTEGER,
  CHECK (paid_from = 'bank' OR studio_id IS NOT NULL),
  CHECK ((removed_at IS NULL) = (removed_by IS NULL))
) STRICT;
