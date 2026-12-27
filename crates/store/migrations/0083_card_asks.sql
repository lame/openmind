-- Members without a card are asked for one at most once a day. This is when they last were.
ALTER TABLE imports ADD COLUMN cards_asked_at INTEGER;
