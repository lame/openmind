-- Whether anyone has a product, asked before its terms can change.
-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE INDEX entitlements_product ON entitlements (product_id);
CREATE INDEX order_lines_product ON order_lines (product_id);
