-- How many days someone has to pay the bill of a private session, for the options that are paid by
-- invoice.
CREATE TABLE appointment_bills (
  appointment_option_id TEXT PRIMARY KEY REFERENCES appointment_options,
  pay_days INTEGER NOT NULL CHECK (pay_days BETWEEN 1 AND 90)
) STRICT, WITHOUT ROWID;
