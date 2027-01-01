-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

ALTER TABLE contact_points ADD COLUMN added_later INTEGER NOT NULL DEFAULT 0 CHECK (added_later IN (0,1));

ALTER TABLE guardianships ADD COLUMN with_role INTEGER NOT NULL DEFAULT 0 CHECK (with_role IN (0,1));

ALTER TABLE payment_customers ADD COLUMN read_at INTEGER;
UPDATE payment_customers SET read_at = 0 WHERE EXISTS (SELECT 1 FROM payment_methods AS m
  WHERE m.person_id = payment_customers.person_id AND m.merchant_id = payment_customers.merchant_id);

CREATE INDEX form_answers_signer ON form_answers (signed_by) WHERE signed_by IS NOT NULL;
