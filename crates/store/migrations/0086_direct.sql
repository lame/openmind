-- The old system can also be read directly, without files.
-- Fetched: when it was last read so, and what it said everything of.
ALTER TABLE imports ADD COLUMN fetched_json TEXT;
-- A merchant has one account at the system that its studios leave.
CREATE UNIQUE INDEX one_old_system ON connections (merchant_id)
  WHERE service IN ('mindbody','arketa') AND state <> 'removed';
