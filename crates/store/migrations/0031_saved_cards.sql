-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE TABLE payment_customers (
  person_id TEXT NOT NULL REFERENCES people,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_customer TEXT NOT NULL,
  PRIMARY KEY (person_id, merchant_id),
  UNIQUE (merchant_id, provider_customer)
) STRICT, WITHOUT ROWID;

CREATE INDEX payment_methods_person ON payment_methods (person_id);
-- The one that memberships are charged to.
CREATE UNIQUE INDEX one_default_method ON payment_methods (person_id, merchant_id)
  WHERE is_default = 1 AND state = 'usable';

-- A try to charge a saved card while the person was not there. Any other payment by card is made in
-- a form.
CREATE TABLE saved_card_payments (
  payment_id TEXT PRIMARY KEY REFERENCES payments,
  payment_method_id TEXT NOT NULL REFERENCES payment_methods
) STRICT, WITHOUT ROWID;
