//! The balance that a payment provider keeps for a merchant, line by line, and what each line means
//! for the books. Its fees and payouts are read there and never worked out by us.
//!
//! The same account may take money that was not paid here, such as on an old website. The books do
//! not know that money, so each line is split in what the books have and what is from elsewhere.

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::books::{
    BalancedEntry, BooksError, Posting, dispute_opened, fee, paid_back_elsewhere, payout,
};
use crate::money::{AmountError, Cents};

/// What a line is about, once it was compared with what we know.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    /// A payment that was made here.
    Payment,
    /// Money that was paid back from here.
    Refund,
    /// A payment that the client got nothing for, or its way back. The books never saw it.
    Unused,
    /// Paid back at the provider itself, so nobody took anything from the client here.
    PaidBackThere,
    /// A client's bank took a payment back. Above zero, the studio won.
    Dispute,
    /// A bill of the provider.
    ProviderFee,
    Payout,
    /// Of a sale that was not made here.
    Elsewhere,
    /// We do not know what it is.
    Unknown,
}

impl LineKind {
    /// A person has to look at it, because the books cannot tell the whole of it.
    pub fn needs_person(self) -> bool {
        match self {
            Self::PaidBackThere | Self::Dispute | Self::Unknown => true,
            Self::Payment
            | Self::Refund
            | Self::Unused
            | Self::ProviderFee
            | Self::Payout
            | Self::Elsewhere => false,
        }
    }
}

/// A line of the balance. What left it is below zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BalanceLine {
    pub kind: LineKind,
    /// Before the fees, which are taken from it.
    pub amount: Cents,
    pub processing_fee: Cents,
    pub platform_fee: Cents,
}

/// Money in the balance, by whose it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    /// What the books have as `provider_clearing`.
    pub books: Cents,
    pub elsewhere: Cents,
}

impl Share {
    pub fn plus(self, other: Self) -> Result<Self, AmountError> {
        Ok(Self {
            books: self.books.plus(other.books)?,
            elsewhere: self.elsewhere.plus(other.elsewhere)?,
        })
    }

    /// What is in the balance after a payout. It may have sent money that was there before we read
    /// the first line, but never more than there was, so nothing is left below zero.
    pub fn after_payout(self, line: &BalanceLine, share: Self) -> Result<Self, AmountError> {
        let left = self.plus(share)?;
        let all = left.books.plus(left.elsewhere)?;
        // When the provider takes money from the bank, it takes no more than was missing.
        let is_wrong = if line.amount > Cents::ZERO {
            all > Cents::ZERO
        } else {
            all < Cents::ZERO
        };
        Ok(if is_wrong {
            Self {
                elsewhere: left.books.negated(),
                ..left
            }
        } else {
            left
        })
    }

    #[must_use]
    pub fn negated(self) -> Self {
        Self {
            books: self.books.negated(),
            elsewhere: self.elsewhere.negated(),
        }
    }
}

/// What a line does to the books.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Booked {
    pub share: Share,
    /// None of them for the amount of a payment or a refund, because the books have it already.
    pub entries: Vec<BalancedEntry>,
}

/// `before` is what was in the balance until then.
pub fn book(line: &BalanceLine, before: Share) -> Result<Booked, BooksError> {
    write(line, share_of(line, before)?)
}

/// A payout that the bank sent back, or that was called off. Each part goes back where it came from.
/// `first` is the line of the payout itself, and `went` is its share.
pub fn book_return(
    line: &BalanceLine,
    (first, went): (&BalanceLine, Share),
) -> Result<Booked, BooksError> {
    let fees = first.processing_fee.plus(first.platform_fee)?;
    let books = went.books.plus(fees)?.negated();
    let elsewhere = line.amount.minus(books)?;
    write(line, Share { books, elsewhere })
}

/// The same, when we never saw the payout leave. So the books do not have it either.
pub fn book_unseen_return(line: &BalanceLine) -> Result<Booked, BooksError> {
    let elsewhere = line.amount;
    write(
        line,
        Share {
            books: Cents::ZERO,
            elsewhere,
        },
    )
}

/// Whose the amount is, before the fees.
fn share_of(line: &BalanceLine, before: Share) -> Result<Share, AmountError> {
    let amount = line.amount;
    Ok(match line.kind {
        LineKind::Payment
        | LineKind::Refund
        | LineKind::PaidBackThere
        | LineKind::Dispute
        | LineKind::ProviderFee => Share {
            books: amount,
            elsewhere: Cents::ZERO,
        },
        LineKind::Unused | LineKind::Elsewhere | LineKind::Unknown => Share {
            books: Cents::ZERO,
            elsewhere: amount,
        },
        LineKind::Payout => split_payout(amount, before)?,
    })
}

fn write(line: &BalanceLine, of_amount: Share) -> Result<Booked, BooksError> {
    let fees = line.processing_fee.plus(line.platform_fee)?;
    if matches!(line.kind, LineKind::Elsewhere | LineKind::Unknown) {
        let of_fees = Share {
            books: Cents::ZERO,
            elsewhere: fees,
        };
        return Ok(Booked {
            share: of_amount.plus(of_fees.negated())?,
            entries: Vec::new(),
        });
    }
    let of_fees = Share {
        books: fees,
        elsewhere: Cents::ZERO,
    };
    // A bill of the provider is a fee that no payment had.
    let billed = match line.kind {
        LineKind::ProviderFee => line.amount.negated(),
        LineKind::Payment
        | LineKind::Refund
        | LineKind::Unused
        | LineKind::PaidBackThere
        | LineKind::Dispute
        | LineKind::Payout
        | LineKind::Elsewhere
        | LineKind::Unknown => Cents::ZERO,
    };
    let fee = fee(line.processing_fee.plus(billed)?, line.platform_fee)?;
    let entry = entry_of(line, of_amount)?;
    Ok(Booked {
        share: of_amount.plus(of_fees.negated())?,
        entries: entry.into_iter().chain(fee).collect(),
    })
}

fn entry_of(line: &BalanceLine, share: Share) -> Posting {
    let gone = line.amount.negated();
    match line.kind {
        LineKind::PaidBackThere => paid_back_elsewhere(gone),
        LineKind::Dispute => dispute_opened(gone),
        LineKind::Payout => payout(share.books.negated()),
        LineKind::Payment
        | LineKind::Refund
        | LineKind::Unused
        | LineKind::ProviderFee
        | LineKind::Elsewhere
        | LineKind::Unknown => Ok(None),
    }
}

/// Money from elsewhere goes to the bank first, and then what the books have. What is still left
/// was in the account before we read it, so it is from elsewhere too. The books never say that more
/// went to the bank than they knew of.
fn split_payout(amount: Cents, before: Share) -> Result<Share, AmountError> {
    // When the provider takes money from the bank, it is the same the other way round.
    let is_in = amount > Cents::ZERO;
    let (out, before) = if is_in {
        (amount, before.negated())
    } else {
        (amount.negated(), before)
    };
    let from_elsewhere = before.elsewhere.clamp(Cents::ZERO, out);
    let from_books = before.books.clamp(Cents::ZERO, out.minus(from_elsewhere)?);
    let share = Share {
        books: from_books,
        elsewhere: out.minus(from_books)?,
    };
    Ok(if is_in { share } else { share.negated() })
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PayoutState {
    OnTheWay,
    Arrived,
    /// The bank sent it back, or it was called off.
    Failed,
}

/// The provider names the day when it is there. Only a payout that failed is told of again.
pub fn payout_state(has_failed: bool, arrives_on: Date, today: Date) -> PayoutState {
    if has_failed {
        PayoutState::Failed
    } else if arrives_on <= today {
        PayoutState::Arrived
    } else {
        PayoutState::OnTheWay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::Account;
    use proptest::prelude::*;

    fn cents(amount: i64) -> Cents {
        Cents::new(amount).unwrap()
    }

    fn share(books: i64, elsewhere: i64) -> Share {
        Share {
            books: cents(books),
            elsewhere: cents(elsewhere),
        }
    }

    fn line(kind: LineKind, amount: i64, fees: (i64, i64)) -> BalanceLine {
        BalanceLine {
            kind,
            amount: cents(amount),
            processing_fee: cents(fees.0),
            platform_fee: cents(fees.1),
        }
    }

    fn on(booked: &Booked, account: &Account) -> i64 {
        let lines = booked.entries.iter().flat_map(BalancedEntry::lines);
        let of_it = lines.filter(|line| line.account == *account);
        Cents::sum(of_it.map(|line| line.amount)).unwrap().get()
    }

    #[test]
    fn only_the_fees_of_a_payment_are_new_to_the_books() {
        let booked = book(
            &line(LineKind::Payment, 10_000, (320, 80)),
            Share::default(),
        )
        .unwrap();
        assert_eq!(booked.share, share(9_600, 0));
        assert_eq!(on(&booked, &Account::ProcessingFees), 320);
        assert_eq!(on(&booked, &Account::PlatformFees), 80);
        assert_eq!(on(&booked, &Account::ProviderClearing), -400);
    }

    #[test]
    fn a_sale_from_elsewhere_stays_out_of_the_books_with_its_fees() {
        for kind in [LineKind::Elsewhere, LineKind::Unknown] {
            let booked = book(&line(kind, 10_000, (320, 0)), Share::default()).unwrap();
            assert_eq!((booked.share, booked.entries.len()), (share(0, 9_680), 0));
        }
        let unused = book(&line(LineKind::Unused, 10_000, (320, 0)), Share::default()).unwrap();
        assert_eq!(unused.share, share(-320, 10_000), "its fee is ours");
        assert_eq!(on(&unused, &Account::ProcessingFees), 320);
    }

    #[test]
    fn what_was_lost_is_a_cost_and_what_was_won_takes_it_back() {
        let lost = book(
            &line(LineKind::Dispute, -5_000, (1_500, 0)),
            Share::default(),
        )
        .unwrap();
        assert_eq!(on(&lost, &Account::DisputeLoss), 5_000);
        assert_eq!(on(&lost, &Account::ProcessingFees), 1_500);
        assert_eq!(lost.share, share(-6_500, 0));
        let won = book(&line(LineKind::Dispute, 5_000, (0, 0)), Share::default()).unwrap();
        assert_eq!(on(&won, &Account::DisputeLoss), -5_000);
        let there = book(
            &line(LineKind::PaidBackThere, -900, (0, 0)),
            Share::default(),
        )
        .unwrap();
        assert_eq!(on(&there, &Account::OtherExpense), 900);
        let bill = book(&line(LineKind::ProviderFee, -200, (0, 0)), Share::default()).unwrap();
        assert_eq!(on(&bill, &Account::ProcessingFees), 200);
    }

    #[test]
    fn a_payout_takes_what_is_from_elsewhere_first() {
        for (amount, before, wanted) in [
            (-5_000, share(9_000, 0), share(-5_000, 0)),
            (-5_000, share(9_000, 2_000), share(-3_000, -2_000)),
            (-5_000, share(3_000, 1_000), share(-3_000, -2_000)),
            (-5_000, share(9_000, -500), share(-5_000, 0)),
            (-5_000, share(-300, 0), share(0, -5_000)),
            (700, share(-500, 0), share(500, 200)),
            (700, share(-900, -100), share(600, 100)),
        ] {
            assert_eq!(split_payout(cents(amount), before), Ok(wanted), "{amount}");
        }
    }

    #[test]
    fn a_payout_that_comes_back_goes_where_it_came_from() {
        let first = line(LineKind::Payout, -5_000, (50, 0));
        let gone = book(&first, share(9_000, 2_000)).unwrap();
        assert_eq!(gone.share, share(-3_050, -2_000));
        assert_eq!(on(&gone, &Account::Bank), 3_000);
        let back = line(LineKind::Payout, 5_000, (0, 0));
        let back = book_return(&back, (&first, gone.share)).unwrap();
        assert_eq!(back.share, share(3_000, 2_000), "its fee stays");
        assert_eq!(on(&back, &Account::Bank), -3_000);
    }

    #[test]
    fn a_payout_may_send_what_was_there_before_us() {
        let after = |amount, before: Share| {
            let payout = line(LineKind::Payout, amount, (0, 0));
            let booked = book(&payout, before).unwrap();
            before.after_payout(&payout, booked.share).unwrap()
        };
        assert_eq!(after(-5_000, share(0, 0)), share(0, 0));
        assert_eq!(after(-5_000, share(9_941, 0)), share(4_941, 0));
        // An old sale was paid back, so there was more than we know of.
        assert_eq!(after(-3_000, share(0, -2_000)), share(0, 0));
        assert_eq!(after(-8_000, share(10_000, -2_000)), share(2_000, -2_000));
        assert_eq!(after(5_000, share(0, 0)), share(0, 0));
        assert_eq!(after(5_000, share(-5_000, 0)), share(0, 0));
    }

    #[test]
    fn a_payout_is_there_on_its_day_unless_it_failed() {
        let day = |text: &str| text.parse().unwrap();
        let state = |failed, today| payout_state(failed, day("2027-01-08"), day(today));
        assert_eq!(state(false, "2027-01-07"), PayoutState::OnTheWay);
        assert_eq!(state(false, "2027-01-08"), PayoutState::Arrived);
        assert_eq!(state(true, "2027-01-07"), PayoutState::Failed);
    }

    const ALL: [LineKind; 9] = [
        LineKind::Payment,
        LineKind::Refund,
        LineKind::Unused,
        LineKind::PaidBackThere,
        LineKind::Dispute,
        LineKind::ProviderFee,
        LineKind::Payout,
        LineKind::Elsewhere,
        LineKind::Unknown,
    ];

    #[test]
    fn no_cent_is_lost_and_the_books_follow_their_share() {
        let amount = || -1_000_000_i64..1_000_000;
        proptest!(|(
            kind in proptest::sample::select(&ALL[..]),
            moved in amount(), books in amount(), elsewhere in amount(),
            fees in (0_i64..5_000, 0_i64..5_000),
        )| {
            let booked = book(&line(kind, moved, fees), share(books, elsewhere)).unwrap();
            let all = booked.share.books.plus(booked.share.elsewhere).unwrap();
            let fees = fees.0.saturating_add(fees.1);
            prop_assert_eq!(all.get(), moved.saturating_sub(fees));
            // The payment or the refund itself was written when it was made.
            let is_written = matches!(kind, LineKind::Payment | LineKind::Refund);
            let before = if is_written { moved } else { 0 };
            let clearing = on(&booked, &Account::ProviderClearing).saturating_add(before);
            prop_assert_eq!(clearing, booked.share.books.get());
        });
    }
}
