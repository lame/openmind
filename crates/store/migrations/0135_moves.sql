-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Where a move stands. There is one row at most: the old side's ticket or the new side's copy.
CREATE TABLE moves (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  side TEXT NOT NULL CHECK (side IN ('old','new')),
  state TEXT NOT NULL CHECK (state IN (
    'open','taken','stopping','stopped','moved',
    'ready','rehearsing','rehearsed','going','copying','arrived')),
  facts_json TEXT NOT NULL,                 -- OldSide or NewSide
  changed_at INTEGER NOT NULL
) STRICT;

-- What a "no" said while the instance was stopped or moved. One for each person or phone number.
CREATE TABLE kept_noes (
  kind TEXT NOT NULL CHECK (kind IN ('email','text')),
  about TEXT NOT NULL,                      -- what makes it one for each person or phone
  request_json TEXT NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (kind, about)
) STRICT, WITHOUT ROWID;

-- Addresses that this instance had before it came here.
CREATE TABLE moved_from (
  address TEXT PRIMARY KEY,
  at INTEGER NOT NULL,
  is_told INTEGER NOT NULL CHECK (is_told IN (0,1)),
  claim_sealed TEXT                         -- the claim that tells the old side it works, until it heard
) STRICT;
