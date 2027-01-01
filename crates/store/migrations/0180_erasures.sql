-- Who was erased. It outlives a restore, so an old copy cannot bring them back.
CREATE TABLE erasures (
  person_id TEXT PRIMARY KEY,   -- no reference: an old copy may not have them yet, or any more
  called TEXT NOT NULL,         -- what stands in the place of the name
  erased_at INTEGER NOT NULL,
  kept_at INTEGER               -- when the bucket got it too
) STRICT;
-- Keyed hashes of what another system may bring again. They cannot be read back.
CREATE TABLE erased_marks (
  mark TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES erasures (person_id)
) STRICT, WITHOUT ROWID;
-- What another company still has of them. A row goes once it is gone there.
CREATE TABLE erasure_errands (
  errand_id INTEGER PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES erasures (person_id),
  service TEXT NOT NULL CHECK (service IN ('stripe','mailchimp','twilio','files')),
  place TEXT NOT NULL,          -- the merchant, or the connection of mailchimp
  reference TEXT NOT NULL,
  made_at INTEGER NOT NULL,
  tried_at INTEGER,             -- when it last failed
  UNIQUE (service, place, reference)
) STRICT;
