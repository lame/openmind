-- Copied from docs/design/schema.sql, which explains the conventions. A test compares the two.

-- Only in a try-out studio, where everything outside is made up. The row is written when the database
-- is empty, and never later, so a real instance can't become one, nor one a real instance.
CREATE TABLE try_outs (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  made_at INTEGER NOT NULL
) STRICT;

-- What a try-out studio would have sent. The oldest go when there are too many.
CREATE TABLE try_out_mails (
  mail_no INTEGER PRIMARY KEY,
  to_email TEXT NOT NULL,                   -- only at example.com
  subject TEXT NOT NULL,
  body TEXT NOT NULL,
  sent_at INTEGER NOT NULL
) STRICT;
CREATE INDEX try_out_mails_of ON try_out_mails(to_email, mail_no);
