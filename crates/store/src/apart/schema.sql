-- What the copy for reports has: these tables and columns, and nothing else. Everything here is also in
-- the live database, under the same name and with the same key. It has no rules of its own, because only
-- the live database checks. Never in it: sign-ins, sessions, keys, secrets, health answers, notes, the
-- text of messages, addresses, birthdays. What is added here goes into TABLES in apart.rs too.
CREATE TABLE company (one INTEGER PRIMARY KEY, default_locale TEXT) STRICT;
CREATE TABLE studios (studio_id TEXT PRIMARY KEY, merchant_id TEXT) STRICT;
CREATE TABLE services (service_id TEXT PRIMARY KEY, copy_json TEXT) STRICT;
CREATE TABLE products (
  product_id TEXT PRIMARY KEY,
  merchant_id TEXT,
  kind TEXT,
  copy_json TEXT,
  terms_json TEXT
) STRICT;
CREATE TABLE people (
  person_id TEXT PRIMARY KEY,
  given_name TEXT,
  family_name TEXT,
  home_studio_id TEXT
) STRICT;
CREATE TABLE sessions (
  session_id TEXT PRIMARY KEY,
  service_id TEXT,
  studio_id TEXT,
  starts_at INTEGER,
  ends_at INTEGER,
  local_on TEXT,
  local_time TEXT,
  capacity INTEGER,
  online_capacity INTEGER,
  state TEXT,
  appointment_option_id TEXT
) STRICT;
CREATE INDEX sessions_day ON sessions (studio_id, local_on, starts_at);
CREATE TABLE session_staff (
  session_id TEXT,
  person_id TEXT,
  duty TEXT,
  PRIMARY KEY (session_id, person_id)
) STRICT, WITHOUT ROWID;
CREATE TABLE bookings (
  booking_id TEXT PRIMARY KEY,
  session_id TEXT,
  person_id TEXT,
  state TEXT
) STRICT;
CREATE INDEX bookings_person ON bookings (person_id);
CREATE INDEX bookings_session ON bookings (session_id, state);
CREATE TABLE booking_orders (
  booking_id TEXT,
  order_id TEXT,
  part TEXT,
  PRIMARY KEY (booking_id, order_id)
) STRICT, WITHOUT ROWID;
CREATE TABLE memberships (
  membership_id TEXT PRIMARY KEY,
  person_id TEXT,
  merchant_id TEXT,
  studio_id TEXT,
  state TEXT,
  started_on TEXT,
  end_on TEXT
) STRICT;
CREATE INDEX memberships_began ON memberships (studio_id, started_on);
CREATE INDEX memberships_over ON memberships (studio_id, end_on) WHERE end_on IS NOT NULL;
CREATE INDEX memberships_person ON memberships (person_id);
CREATE TABLE billing_periods (
  membership_id TEXT,
  period_from_on TEXT,
  amount_cents INTEGER,
  earned_cents INTEGER,
  PRIMARY KEY (membership_id, period_from_on)
) STRICT, WITHOUT ROWID;
CREATE TABLE entitlements (
  entitlement_id TEXT PRIMARY KEY,
  person_id TEXT,
  product_id TEXT,
  merchant_id TEXT,
  source TEXT,
  source_id TEXT,
  uses_granted INTEGER,
  value_cents INTEGER,
  starts_on TEXT,
  expires_on TEXT,
  state TEXT
) STRICT;
CREATE INDEX entitlements_person ON entitlements (person_id, state);
CREATE TABLE entitlement_uses (
  use_id TEXT PRIMARY KEY,
  entitlement_id TEXT,
  booking_id TEXT,
  uses INTEGER,
  reason TEXT,
  value_cents INTEGER,
  at INTEGER
) STRICT;
CREATE INDEX uses_entitlement ON entitlement_uses (entitlement_id);
CREATE INDEX uses_booking ON entitlement_uses (booking_id);
CREATE TABLE earned_uses (use_id TEXT PRIMARY KEY) STRICT;
CREATE TABLE orders (
  order_id TEXT PRIMARY KEY,
  number INTEGER,
  merchant_id TEXT,
  studio_id TEXT,
  buyer_id TEXT,
  channel TEXT,
  state TEXT,
  tax_cents INTEGER,
  tip_cents INTEGER,
  total_cents INTEGER,
  paid_at INTEGER
) STRICT;
CREATE INDEX orders_sold ON orders (studio_id, paid_at) WHERE paid_at IS NOT NULL;
CREATE TABLE order_lines (
  order_line_id TEXT PRIMARY KEY,
  order_id TEXT,
  product_id TEXT,
  quantity INTEGER,
  discount_cents INTEGER,
  tax_cents INTEGER,
  total_cents INTEGER
) STRICT;
CREATE INDEX order_lines_order ON order_lines (order_id);
CREATE TABLE refunds (
  refund_id TEXT PRIMARY KEY,
  amount_cents INTEGER,
  state TEXT,
  created_at INTEGER
) STRICT;
CREATE INDEX refunds_made ON refunds (created_at);
CREATE TABLE refund_parts (
  refund_id TEXT PRIMARY KEY,
  order_line_id TEXT,
  unearned_cents INTEGER,
  earned_cents INTEGER
) STRICT;
CREATE INDEX refund_parts_line ON refund_parts (order_line_id);
CREATE TABLE gift_cards (
  gift_card_id TEXT PRIMARY KEY,
  merchant_id TEXT,
  order_line_id TEXT,
  amount_cents INTEGER,
  state TEXT
) STRICT;
CREATE TABLE credit_moves (move_id TEXT PRIMARY KEY, merchant_id TEXT, amount_cents INTEGER) STRICT;
CREATE TABLE pay_statements (
  statement_id TEXT PRIMARY KEY,
  studio_id TEXT,
  total_cents INTEGER,
  to_pay_cents INTEGER,
  paid_on TEXT
) STRICT;
CREATE TABLE journal_entries (entry_id TEXT PRIMARY KEY, merchant_id TEXT) STRICT;
CREATE TABLE journal_lines (
  entry_id TEXT,
  line INTEGER,
  account TEXT,
  amount_cents INTEGER,
  PRIMARY KEY (entry_id, line)
) STRICT, WITHOUT ROWID;
CREATE INDEX journal_account ON journal_lines (account, entry_id);
CREATE TABLE imports (import_id TEXT PRIMARY KEY, studio_id TEXT, state TEXT) STRICT;
CREATE TABLE import_rows (
  import_id TEXT,
  part TEXT,
  outside_id TEXT,
  our_id TEXT,
  made INTEGER,
  ours_since INTEGER,
  PRIMARY KEY (import_id, part, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX import_rows_ours ON import_rows (our_id) WHERE our_id IS NOT NULL;
CREATE TABLE past_visits (
  import_id TEXT,
  outside_id TEXT,
  person_id TEXT,
  on_day TEXT,
  outcome TEXT,
  PRIMARY KEY (import_id, outside_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX past_visits_person ON past_visits (person_id, on_day);
CREATE INDEX past_visits_day ON past_visits (import_id, on_day);
CREATE VIEW followed AS
SELECT our_id FROM import_rows JOIN imports USING (import_id)
WHERE our_id IS NOT NULL AND made = 1 AND ours_since IS NULL AND state IN ('open','applied');
-- Where it stands. There is one row, or none while it is empty.
CREATE TABLE _copy (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  form TEXT NOT NULL,
  number INTEGER NOT NULL,
  mark TEXT NOT NULL,
  at INTEGER NOT NULL,
  filling_json TEXT
) STRICT;
