-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- The plan that a discount code belongs to. A sale with the code counts for that plan.
CREATE TABLE plan_codes (
  discount_id TEXT PRIMARY KEY REFERENCES discounts,
  plan_id TEXT NOT NULL REFERENCES marketing_plans
) STRICT, WITHOUT ROWID;
CREATE INDEX plan_codes_plan ON plan_codes (plan_id);

-- The discount code that a short link brings along, so that nobody has to type it.
CREATE TABLE link_codes (
  code TEXT PRIMARY KEY REFERENCES short_links,
  discount_id TEXT NOT NULL REFERENCES discounts
) STRICT, WITHOUT ROWID;

CREATE INDEX discount_uses_order ON discount_uses (order_id);
