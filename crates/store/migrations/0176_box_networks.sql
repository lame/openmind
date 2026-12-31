-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE INDEX box_payments_network ON box_payments (network_hash) WHERE network_hash IS NOT NULL;
