-- The books. No row is ever changed or removed.

-- Double entry, append-only. A mistake is fixed by a reversing entry.
CREATE TABLE journal_entries (
  entry_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT REFERENCES studios,
  on_day TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('sale','payment','fee','refund','dispute','payout','revenue_earned','breakage','gift_issued','credit_change','instructor_pay','expense','opening_balance','reversal','adjustment')),
  source_kind TEXT NOT NULL,
  source_id TEXT NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1,      -- 2 and up: posted again after a reversal
  reverses TEXT UNIQUE REFERENCES journal_entries,
  created_at INTEGER NOT NULL,
  UNIQUE (kind, source_kind, source_id, revision)
) STRICT;
CREATE INDEX journal_day ON journal_entries (merchant_id, on_day);

CREATE TABLE journal_lines (
  entry_id TEXT NOT NULL REFERENCES journal_entries,
  line INTEGER NOT NULL,
  account TEXT NOT NULL CHECK (account IN ('cash_on_hand','provider_clearing','bank','receivable','deferred_revenue','gift_card_liability','client_credit','tax_payable','tips_payable','instructor_payable','due_between_studios','revenue_classes','revenue_courses','revenue_memberships','revenue_retail','revenue_rental','revenue_video','revenue_fees','breakage_income','processing_fees','platform_fees','instructor_cost','other_expense','dispute_loss','opening_equity')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0), -- debit positive, credit negative; an entry sums to 0
  other_merchant_id TEXT REFERENCES merchants, -- who the other side is, for due_between_studios
  PRIMARY KEY (entry_id, line),
  CHECK ((account = 'due_between_studios') = (other_merchant_id IS NOT NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX journal_account ON journal_lines (account, entry_id);

CREATE TRIGGER journal_entries_fixed BEFORE UPDATE ON journal_entries BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_entries_kept BEFORE DELETE ON journal_entries BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
-- INSERT OR REPLACE would delete without the trigger above, so an existing id is refused too.
CREATE TRIGGER journal_entries_new BEFORE INSERT ON journal_entries
WHEN EXISTS (SELECT 1 FROM journal_entries e WHERE e.entry_id = NEW.entry_id
             OR (e.kind = NEW.kind AND e.source_kind = NEW.source_kind AND e.source_id = NEW.source_id AND e.revision = NEW.revision))
BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_new BEFORE INSERT ON journal_lines
WHEN EXISTS (SELECT 1 FROM journal_lines l WHERE l.entry_id = NEW.entry_id AND l.line = NEW.line)
BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_fixed BEFORE UPDATE ON journal_lines BEGIN SELECT raise(ABORT, 'journal is append-only'); END;
CREATE TRIGGER journal_lines_kept BEFORE DELETE ON journal_lines BEGIN SELECT raise(ABORT, 'journal is append-only'); END;

CREATE TABLE cash_counts (
  cash_count_id TEXT PRIMARY KEY,
  merchant_id TEXT NOT NULL REFERENCES merchants,
  studio_id TEXT NOT NULL REFERENCES studios,
  counted_by TEXT NOT NULL REFERENCES people,
  counted_cents INTEGER NOT NULL CHECK (counted_cents >= 0),
  expected_cents INTEGER NOT NULL,          -- cash_on_hand at that moment; a difference is an entry, with a note
  note TEXT,
  at INTEGER NOT NULL
) STRICT;

CREATE TABLE book_closings (
  merchant_id TEXT NOT NULL REFERENCES merchants,
  through_on TEXT NOT NULL,
  closed_by TEXT NOT NULL REFERENCES people,
  closed_at INTEGER NOT NULL,
  PRIMARY KEY (merchant_id, through_on)
) STRICT, WITHOUT ROWID;
