-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

CREATE TABLE payouts (
  payout_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  provider_ref TEXT NOT NULL,
  amount_cents INTEGER NOT NULL,
  arrives_on TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('on_the_way','arrived','failed')),
  UNIQUE (merchant_id, provider_ref)
) STRICT;

CREATE TABLE payments (
  payment_id TEXT PRIMARY KEY,
  order_id TEXT NOT NULL REFERENCES orders,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  tender TEXT NOT NULL CHECK (tender IN ('card','bank','cash','check','gift_card','credit','external')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  fee_cents INTEGER,                        -- the provider's; NULL until it tells us
  platform_fee_base_cents INTEGER NOT NULL CHECK (platform_fee_base_cents BETWEEN 0 AND amount_cents), -- without tax and tips
  platform_fee_cents INTEGER,               -- Openmind Cloud's share, as read from the provider; 0 when self-hosted
  state TEXT NOT NULL CHECK (state IN ('starting','needs_client','processing','cancelling','succeeded','failed','cancelled','uncertain')),
  provider_ref TEXT,
  attempt INTEGER NOT NULL CHECK (attempt > 0),
  idempotency_key TEXT NOT NULL UNIQUE,     -- always made from payment_id: one try, one key
  failure TEXT,                             -- PaymentFailure code, closed set
  payout_id TEXT REFERENCES payouts,
  created_at INTEGER NOT NULL,
  settled_at INTEGER
) STRICT;
CREATE UNIQUE INDEX payments_provider ON payments (merchant_id, provider_ref) WHERE provider_ref IS NOT NULL;
CREATE INDEX payments_order ON payments (order_id);
-- A new try cannot start while an earlier one could still take money.
CREATE UNIQUE INDEX one_open_payment ON payments (order_id)
  WHERE state IN ('starting','needs_client','processing','cancelling','uncertain');
-- An order is paid by card or bank at most once. Two cards for one order are two orders.
CREATE UNIQUE INDEX one_provider_payment ON payments (order_id)
  WHERE tender IN ('card','bank') AND state IN ('starting','needs_client','processing','cancelling','uncertain','succeeded');

CREATE TABLE refunds (
  refund_id TEXT PRIMARY KEY,
  payment_id TEXT NOT NULL REFERENCES payments,
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  destination TEXT NOT NULL CHECK (destination IN ('original','credit','cash')),
  platform_fee_returned_cents INTEGER,      -- as read from the provider
  made_at_provider INTEGER NOT NULL DEFAULT 0 CHECK (made_at_provider IN (0,1)), -- started in the studio's Stripe dashboard
  state TEXT NOT NULL CHECK (state IN ('starting','processing','succeeded','failed','uncertain')),
  reason TEXT NOT NULL,
  provider_ref TEXT,
  idempotency_key TEXT NOT NULL UNIQUE,
  by_person_id TEXT REFERENCES people,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TRIGGER refund_not_more BEFORE INSERT ON refunds
WHEN NEW.amount_cents + (SELECT coalesce(sum(amount_cents), 0) FROM refunds WHERE payment_id = NEW.payment_id AND state <> 'failed')
     > (SELECT amount_cents FROM payments WHERE payment_id = NEW.payment_id)
BEGIN SELECT raise(ABORT, 'refund is more than the payment'); END;
CREATE TRIGGER refund_not_more_later BEFORE UPDATE ON refunds
WHEN NEW.state <> 'failed'
 AND NEW.amount_cents + (SELECT coalesce(sum(amount_cents), 0) FROM refunds
                         WHERE payment_id = NEW.payment_id AND state <> 'failed' AND refund_id <> OLD.refund_id)
     > (SELECT amount_cents FROM payments WHERE payment_id = NEW.payment_id)
BEGIN SELECT raise(ABORT, 'refund is more than the payment'); END;
CREATE TRIGGER refund_of_paid BEFORE INSERT ON refunds
WHEN (SELECT state FROM payments WHERE payment_id = NEW.payment_id) <> 'succeeded'
BEGIN SELECT raise(ABORT, 'only a paid payment can be refunded'); END;

-- What each refund took, so that the next one of the same line takes only what is left. Without a
-- line it is the tip that went back.
CREATE TABLE refund_parts (
  refund_id TEXT PRIMARY KEY REFERENCES refunds,
  order_line_id TEXT REFERENCES order_lines,
  tax_cents INTEGER NOT NULL CHECK (tax_cents >= 0),
  unearned_cents INTEGER NOT NULL CHECK (unearned_cents >= 0), -- from what the client had still to get
  earned_cents INTEGER NOT NULL CHECK (earned_cents >= 0)
) STRICT;
CREATE INDEX refund_parts_line ON refund_parts (order_line_id);
CREATE INDEX refunds_payment ON refunds (payment_id);

-- The desk gives up what nobody paid, lists its sales, and finds what a client got.
CREATE INDEX orders_waiting ON orders (expires_at) WHERE state = 'open';
CREATE INDEX orders_studio ON orders (studio_id, number) WHERE paid_at IS NOT NULL;
CREATE INDEX order_lines_person ON order_lines (for_person_id);
