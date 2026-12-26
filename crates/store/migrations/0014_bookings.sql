-- What a booking is tied to: the course it belongs to, the pass it uses, the order that pays for it.
-- Prices end by date; nothing is edited in place, so an old order still explains itself.
CREATE TABLE prices (
  price_id TEXT PRIMARY KEY,
  product_id TEXT NOT NULL REFERENCES products,
  amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
  from_at INTEGER NOT NULL,
  until_at INTEGER,
  audience TEXT NOT NULL CHECK (audience IN ('everyone','new_clients','tagged')),
  audience_tag_id TEXT REFERENCES tags,
  label TEXT
) STRICT;
CREATE INDEX prices_product ON prices (product_id, from_at);

-- What a pass may be used for. A row is one allowed combination; NULL means any.
CREATE TABLE product_coverage (
  product_id TEXT NOT NULL REFERENCES products,
  line INTEGER NOT NULL,
  service_id TEXT REFERENCES services,
  service_tag_id TEXT REFERENCES tags,
  appointment_option_id TEXT REFERENCES appointment_options, -- only this option of the service
  studio_id TEXT REFERENCES studios,
  includes_video INTEGER NOT NULL DEFAULT 0 CHECK (includes_video IN (0,1)),
  PRIMARY KEY (product_id, line)
) STRICT, WITHOUT ROWID;

CREATE TABLE orders (
  order_id TEXT PRIMARY KEY,
  number INTEGER NOT NULL UNIQUE,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios,
  buyer_id TEXT REFERENCES people,          -- NULL: an anonymous sale at the desk
  sold_by TEXT REFERENCES people,
  channel TEXT NOT NULL CHECK (channel IN ('web','ios','android','desk','billing','import')),
  state TEXT NOT NULL CHECK (state IN ('open','awaiting_payment','paid','part_refunded','refunded','void')),
  currency TEXT NOT NULL,
  subtotal_cents INTEGER NOT NULL,
  discount_cents INTEGER NOT NULL,
  tax_cents INTEGER NOT NULL,
  tip_cents INTEGER NOT NULL,
  total_cents INTEGER NOT NULL,
  expires_at INTEGER,
  pay_by_on TEXT,                           -- an invoice: the client owes it, and gets a link to pay
  created_at INTEGER NOT NULL,
  paid_at INTEGER,
  version INTEGER NOT NULL
) STRICT;
CREATE INDEX orders_buyer ON orders (buyer_id, created_at);
CREATE INDEX orders_paid ON orders (merchant_id, paid_at);

CREATE TABLE order_lines (
  order_line_id TEXT PRIMARY KEY,
  order_id TEXT NOT NULL REFERENCES orders,
  product_id TEXT NOT NULL REFERENCES products,
  price_id TEXT REFERENCES prices,
  for_person_id TEXT REFERENCES people,
  quantity INTEGER NOT NULL CHECK (quantity > 0),
  unit_cents INTEGER NOT NULL,
  discount_cents INTEGER NOT NULL,
  tax_cents INTEGER NOT NULL,
  total_cents INTEGER NOT NULL,
  fulfil_json TEXT NOT NULL,                -- Fulfilment: what paying gives (a booking, a course place, a gift)
  fulfilled_at INTEGER
) STRICT;
CREATE INDEX order_lines_order ON order_lines (order_id);

CREATE TABLE course_enrolments (
  course_enrolment_id TEXT PRIMARY KEY,
  course_run_id TEXT NOT NULL REFERENCES course_runs,
  person_id TEXT NOT NULL REFERENCES people,
  order_line_id TEXT REFERENCES order_lines,
  state TEXT NOT NULL CHECK (state IN ('held','enrolled','cancelled')),
  hold_expires_at INTEGER,
  created_at INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX enrolment_once ON course_enrolments (course_run_id, person_id) WHERE state <> 'cancelled';

CREATE TABLE bookings (
  booking_id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions,
  person_id TEXT NOT NULL REFERENCES people,
  booked_by TEXT REFERENCES people,
  course_enrolment_id TEXT REFERENCES course_enrolments,
  attendance_mode TEXT NOT NULL CHECK (attendance_mode IN ('in_person','online')),
  state TEXT NOT NULL CHECK (state IN ('held','waitlisted','offered','booked','cancelled','late_cancelled','attended','no_show')),
  source TEXT NOT NULL CHECK (source IN ('client','staff','import','partner')),
  hold_expires_at INTEGER,
  waitlist_order INTEGER,
  spot TEXT,
  cancelled_at INTEGER,
  checked_in_at INTEGER,
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  CHECK ((state IN ('held','offered')) = (hold_expires_at IS NOT NULL)),
  CHECK (state <> 'waitlisted' OR waitlist_order IS NOT NULL)
) STRICT;
CREATE UNIQUE INDEX booking_once ON bookings (session_id, person_id)
  WHERE state IN ('held','waitlisted','offered','booked','attended','no_show');
CREATE INDEX bookings_person ON bookings (person_id, created_at);
CREATE INDEX bookings_session ON bookings (session_id, state);
CREATE INDEX bookings_holds ON bookings (hold_expires_at) WHERE hold_expires_at IS NOT NULL;

-- The right to attend. A pack gives one; a membership gives one for each period.
CREATE TABLE entitlements (
  entitlement_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people,
  product_id TEXT NOT NULL REFERENCES products,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  source TEXT NOT NULL CHECK (source IN ('order','membership','gift','import','courtesy')),
  source_id TEXT,                           -- order line and unit, membership and period, or outside id
  uses_granted INTEGER CHECK (uses_granted >= 0), -- NULL: unlimited
  value_cents INTEGER NOT NULL,             -- net of tax; spread over its uses as revenue is earned
  starts_on TEXT,                           -- NULL until first use, when the product starts on first use
  expires_on TEXT,
  state TEXT NOT NULL CHECK (state IN ('active','paused','expired','void')),
  created_at INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX entitlement_once ON entitlements (source, source_id) WHERE source_id IS NOT NULL;
CREATE INDEX entitlements_person ON entitlements (person_id, state);
CREATE INDEX entitlements_expiry ON entitlements (expires_on) WHERE state = 'active';

-- Append-only. Uses left = uses_granted - sum(uses).
CREATE TABLE entitlement_uses (
  use_id TEXT PRIMARY KEY,
  entitlement_id TEXT NOT NULL REFERENCES entitlements,
  booking_id TEXT REFERENCES bookings,
  uses INTEGER NOT NULL CHECK (uses <> 0),  -- negative gives a use back
  reason TEXT NOT NULL CHECK (reason IN ('booking','returned','late_cancel_kept','no_show_kept','adjustment')),
  assumed INTEGER NOT NULL DEFAULT 0 CHECK (assumed IN (0,1)), -- imported: we chose the pass, the source did not say
  value_cents INTEGER NOT NULL,
  actor_id TEXT REFERENCES people,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX uses_entitlement ON entitlement_uses (entitlement_id);
CREATE INDEX uses_booking ON entitlement_uses (booking_id);

-- Every order that belongs to a booking: the deposit, the rest, a late fee.
CREATE TABLE booking_orders (
  booking_id TEXT NOT NULL REFERENCES bookings,
  order_id TEXT NOT NULL REFERENCES orders,
  part TEXT NOT NULL CHECK (part IN ('whole','deposit','rest','fee')),
  PRIMARY KEY (booking_id, order_id)
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX booking_order_once ON booking_orders (booking_id, part) WHERE part <> 'fee';
