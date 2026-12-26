-- The A/B tests whose shares move to the better version each day.
CREATE TABLE experiment_moving (
  experiment_id TEXT PRIMARY KEY REFERENCES experiments
) STRICT, WITHOUT ROWID;
