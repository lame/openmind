-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Which emails about the board someone wants. Without a row, all of them.
CREATE TABLE board_emails (
  person_id TEXT PRIMARY KEY REFERENCES people,
  own INTEGER NOT NULL CHECK (own IN (0,1)),    -- about their own tasks and hours
  team INTEGER NOT NULL CHECK (team IN (0,1))   -- about those of everyone, for who leads
) STRICT;
