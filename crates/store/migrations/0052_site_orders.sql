-- What a website wrote with an order that began there.
CREATE TABLE site_orders (
  order_id TEXT PRIMARY KEY REFERENCES orders,
  site_id TEXT NOT NULL REFERENCES sites,
  origin TEXT NOT NULL,
  site_data_json TEXT NOT NULL              -- at most 10 short texts. Never acted on
) STRICT;
