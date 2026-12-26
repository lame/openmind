-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Money that came too late goes back as a refund too. Its payment counts as failed.
DROP TRIGGER refund_of_paid;
CREATE TRIGGER refund_of_paid BEFORE INSERT ON refunds
WHEN (SELECT state <> 'succeeded' AND coalesce(failure, '') <> 'sent_back' FROM payments
      WHERE payment_id = NEW.payment_id)
BEGIN SELECT raise(ABORT, 'only money that came can be refunded'); END;
-- Few refunds are open at a time, so this stays small.
CREATE INDEX refunds_open ON refunds (payment_id) WHERE state IN ('starting','processing','uncertain');
-- Money that came for nothing, for the list of what has to go back.
CREATE INDEX payments_sent_back ON payments (order_id) WHERE failure = 'sent_back';
