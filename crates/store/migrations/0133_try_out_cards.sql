-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- What the made-up provider of cards of a try-out studio knows: its payments and its cards.
CREATE TABLE try_out_cards (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  known_json TEXT NOT NULL
) STRICT;
