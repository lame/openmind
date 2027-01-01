-- A kind of service that gives no good answer now: cards, mail, texts or marketing. A line is there only
-- until the next good answer. It holds no one's details.
CREATE TABLE service_troubles (
  lanes TEXT PRIMARY KEY,                   -- Lanes, closed set in code
  since INTEGER NOT NULL,                   -- the first try that failed
  last_at INTEGER NOT NULL,                 -- and the last one
  faults_in_a_row INTEGER NOT NULL,
  rests_until INTEGER NOT NULL              -- before that, nothing else is sent there
) STRICT;
