-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What becomes of a client whose browser has a connection that a quantum computer could open later.
-- Without the row they are warned. Staff are always refused.
CREATE TABLE older_browsers (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  clients TEXT NOT NULL CHECK (clients IN ('warn','refuse'))
) STRICT;

-- How many browsers had which connection on each day, as they say themselves once a day. Nothing
-- says whose they were.
CREATE TABLE browser_days (
  on_day TEXT NOT NULL,
  of TEXT NOT NULL CHECK (of IN ('staff','client','visitor')),
  connection TEXT NOT NULL CHECK (connection IN ('post_quantum','older','unknown')),
  times INTEGER NOT NULL CHECK (times > 0),
  PRIMARY KEY (on_day, of, connection)
) STRICT, WITHOUT ROWID;
