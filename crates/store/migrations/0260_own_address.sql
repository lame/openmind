-- Where this instance was last worked at, such as https://studio.example. What is sent when nobody asks
-- for anything, such as a reminder, needs it for its links. One line, or none until an owner does
-- something there.
CREATE TABLE own_address (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  origin TEXT NOT NULL
) STRICT;
