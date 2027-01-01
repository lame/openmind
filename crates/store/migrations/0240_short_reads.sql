-- What was found by reading all of a table that grows with the years.

-- From an order to its booking: paying, leaving a checkout, sending money back.
CREATE INDEX booking_orders_order ON booking_orders (order_id);
-- Answers that are kept for a month, and then deleted some at a time.
CREATE INDEX command_receipts_at ON command_receipts (at);
-- How many emails that send themselves were refused since the last one that arrived.
CREATE INDEX auto_email_people_failed ON auto_email_people (settled_at) WHERE state = 'failed';
-- An email to a group: after whom the others still have to be put in line. NULL: nobody is left.
ALTER TABLE campaigns ADD COLUMN line_after TEXT;
