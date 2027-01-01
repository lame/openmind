-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- A payment that the bank of a client took back, and is not settled. What it paid for stands still.
-- It is worked out from the lines of the balance, so a dispute that is won ends it by itself.
CREATE INDEX balance_lines_dispute ON balance_lines (payment_id) WHERE kind = 'dispute';

-- Staff settled it with the client in another way, so what they bought is good again.
CREATE TABLE settled_disputes (
  payment_id TEXT NOT NULL REFERENCES payments,
  -- All that was ever taken back by then, also what came back since. More stops it again.
  ever_taken_cents INTEGER NOT NULL CHECK (ever_taken_cents > 0),
  reason TEXT NOT NULL,
  by_person_id TEXT NOT NULL REFERENCES people,
  at INTEGER NOT NULL,
  PRIMARY KEY (payment_id, ever_taken_cents)
) STRICT, WITHOUT ROWID;

CREATE VIEW stopped_payments AS
SELECT p.payment_id, p.order_id, p.amount_cents, d.taken_cents
FROM (SELECT payment_id, -sum(amount_cents) AS taken_cents,
        -sum(min(amount_cents, 0)) AS ever_taken_cents FROM balance_lines
      WHERE kind = 'dispute' GROUP BY payment_id) AS d
  JOIN payments AS p USING (payment_id)
WHERE d.taken_cents > 0
  AND d.ever_taken_cents > coalesce((SELECT max(s.ever_taken_cents) FROM settled_disputes AS s
                                     WHERE s.payment_id = p.payment_id), 0);
