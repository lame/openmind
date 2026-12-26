use jiff::civil::date;
use proptest::prelude::*;

use super::*;

fn cents(amount: i64) -> Cents {
    Cents::new(amount).unwrap()
}

/// The accounts and amounts of an entry, by name.
fn lines(posting: Posting) -> Vec<(&'static str, i64)> {
    let entry = posting.unwrap().unwrap();
    let line = |line: &Line| (line.account.word(), line.amount.get());
    entry.lines().iter().map(line).collect()
}

/// The balance of each account after all of these.
fn balances(postings: Vec<Posting>) -> BTreeMap<&'static str, i64> {
    let mut sums = BTreeMap::new();
    for (account, amount) in postings.into_iter().flat_map(lines) {
        let sum: &mut i64 = sums.entry(account).or_default();
        *sum = sum.saturating_add(amount);
    }
    sums.retain(|_, sum| *sum != 0);
    sums
}

fn one(sold: SoldAs, amount: i64) -> Sale {
    Sale {
        goods: vec![(sold, cents(amount))],
        ..Sale::default()
    }
}

#[test]
fn an_entry_that_does_not_sum_to_zero_cannot_be_made() {
    let lines = [
        debit(Account::Bank, cents(100)),
        credit(Account::Receivable, cents(99)),
    ];
    assert_eq!(
        BalancedEntry::new(EntryKind::Payment, lines),
        Err(BooksError::NotBalanced(cents(1)))
    );
}

#[test]
fn nothing_is_written_when_no_money_moved() {
    assert_eq!(payment(Tender::Card, Cents::ZERO), Ok(None));
    assert_eq!(sale(&one(SoldAs::Classes, 0)), Ok(None));
}

#[test]
fn a_ten_pack_from_sale_to_the_last_day() {
    let mut year = vec![
        sale(&one(SoldAs::Classes, 12_000)),
        payment(Tender::Card, cents(12_000)),
        fee(cents(378), Cents::ZERO),
    ];
    assert_eq!(
        balances(year.clone()),
        BTreeMap::from([
            ("deferred_revenue", -12_000),
            ("processing_fees", 378),
            ("provider_clearing", 11_622),
        ])
    );
    year.extend((0..8).map(|_| earned(SoldAs::Classes, cents(1_200))));
    year.push(breakage(SoldAs::Classes, cents(2_400)));
    year.push(payout(cents(11_622)));
    assert_eq!(
        balances(year),
        BTreeMap::from([
            ("bank", 11_622),
            ("breakage_income", -2_400),
            ("processing_fees", 378),
            ("revenue_classes", -9_600),
        ])
    );
}

#[test]
fn a_gift_card_is_owed_until_it_is_spent_and_earned() {
    let sold = vec![
        sale(&one(SoldAs::GiftCard, 5_000)),
        payment(Tender::Card, cents(5_000)),
    ];
    let spent = vec![
        sale(&one(SoldAs::Classes, 8_000)),
        payment(Tender::GiftCard, cents(5_000)),
        payment(Tender::Cash, cents(3_000)),
    ];
    assert_eq!(
        balances(sold.clone()),
        BTreeMap::from([
            ("gift_card_liability", -5_000),
            ("provider_clearing", 5_000)
        ])
    );
    assert_eq!(
        balances([sold, spent].concat()),
        BTreeMap::from([
            ("cash_on_hand", 3_000),
            ("deferred_revenue", -8_000),
            ("provider_clearing", 5_000),
        ])
    );
}

#[test]
fn retail_is_earned_at_once_and_tax_and_tips_are_never_income() {
    let order = Sale {
        tax: cents(175),
        tips: cents(300),
        ..one(SoldAs::Retail, 2_500)
    };
    assert_eq!(
        lines(sale(&order)),
        [
            ("receivable", 2_975),
            ("tax_payable", -175),
            ("tips_payable", -300),
            ("revenue_retail", -2_500),
        ]
    );
    assert_eq!(earned(SoldAs::Retail, cents(2_500)), Ok(None));
}

#[test]
fn a_refund_takes_from_each_account_what_the_sale_and_the_visits_put_there() {
    let parts = RefundParts {
        sold: SoldAs::Classes,
        tax: cents(100),
        unearned: cents(700),
        earned: cents(300),
    };
    assert_eq!(
        lines(refund(&[parts], cents(20), Tender::Card)),
        [
            ("provider_clearing", -1_120),
            ("deferred_revenue", 700),
            ("tax_payable", 100),
            ("tips_payable", 20),
            ("revenue_classes", 300),
        ]
    );
    let gift = RefundParts {
        sold: SoldAs::GiftCard,
        tax: Cents::ZERO,
        earned: Cents::ZERO,
        ..parts
    };
    assert_eq!(
        lines(refund(&[gift], Cents::ZERO, Tender::Credit)),
        [("gift_card_liability", 700), ("client_credit", -700)]
    );
}

#[test]
fn a_visit_at_another_studio_of_the_franchise_is_owed_to_it() {
    let (seller, host) = (Id::example(1), Id::example(2));
    let visit = earned_elsewhere(&seller, &host, SoldAs::Classes, cents(1_200)).unwrap();
    let due = |entry: &Option<BalancedEntry>, other: &Id<Merchant>| {
        let account = Account::DueBetweenStudios(other.clone());
        let mut lines = entry.iter().flat_map(BalancedEntry::lines);
        lines
            .find(|line| line.account == account)
            .map(|line| line.amount.get())
    };
    assert_eq!(due(&visit.seller, &host), Some(-1_200));
    assert_eq!(due(&visit.host, &seller), Some(1_200));
    assert_eq!(
        lines(Ok(visit.host)),
        [("revenue_classes", -1_200), ("due_between_studios", 1_200)]
    );
}

#[test]
fn a_dispute_that_is_won_leaves_nothing() {
    let both = vec![dispute_opened(cents(500)), dispute_opened(cents(-500))];
    assert_eq!(balances(both), BTreeMap::new());
}

#[test]
fn a_drawer_with_too_little_is_a_cost() {
    assert_eq!(
        lines(cash_counted(cents(10_000), cents(9_950), Cents::ZERO)),
        [("cash_on_hand", -50), ("other_expense", 50)]
    );
    let right = cash_counted(cents(10_000), cents(10_000), Cents::ZERO);
    assert_eq!(right, Ok(None));
    assert_eq!(
        lines(cash_counted(cents(10_000), cents(10_050), cents(8_000))),
        [
            ("cash_on_hand", -7_950),
            ("bank", 8_000),
            ("other_expense", -50)
        ]
    );
    assert_eq!(
        lines(credit_given(cents(500))),
        [("client_credit", -500), ("other_expense", 500)]
    );
}

#[test]
fn opening_balances_are_closed_with_equity() {
    let start = [
        debit(Account::Bank, cents(100_000)),
        credit(Account::DeferredRevenue, cents(30_000)),
    ];
    assert_eq!(
        lines(opening(start)),
        [
            ("bank", 100_000),
            ("deferred_revenue", -30_000),
            ("opening_equity", -70_000),
        ]
    );
}

#[test]
fn what_belongs_in_a_closed_month_is_dated_today() {
    let (closed, today) = (Some(date(2027, 1, 31)), date(2027, 2, 9));
    assert_eq!(entry_day(date(2027, 1, 31), closed, today), today);
    let open = date(2027, 2, 1);
    assert_eq!(entry_day(open, closed, today), open);
    assert_eq!(entry_day(open, None, today), open);
}

#[test]
fn a_check_names_the_account_and_the_difference() {
    let check = |books, counted| Check {
        account: Account::DeferredRevenue,
        books: cents(books),
        counted: cents(counted),
    };
    let found = mismatches(&[check(-500, -500), check(-500, -520)]).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].over, cents(20));
}

#[test]
fn every_account_reads_back_from_its_name() {
    for word in Account::WORDS {
        let other = (*word == DUE).then(|| Id::example(1));
        let read = Account::read(word, other.clone()).unwrap();
        assert_eq!(read.word(), *word);
        let wrong = other.map_or(Some(Id::example(1)), |_| None);
        assert_eq!(Account::read(word, wrong), None);
    }
    assert_eq!(Account::read("petty_cash", None), None);
}

#[test]
fn income_and_debts_read_as_amounts_above_zero() {
    let entry = sale(&one(SoldAs::Retail, 2_500)).unwrap().unwrap();
    let plain = |line: &Line| (line.account.group(), line.plain().get());
    let found: Vec<_> = entry.lines().iter().map(plain).collect();
    assert_eq!(found, [(Group::Has, 2_500), (Group::Income, 2_500)]);
}

#[test]
fn whatever_the_amounts_an_entry_is_balanced_and_so_is_its_reversal() {
    let amount = || (0_i64..10_000_000).prop_map(cents);
    proptest!(|(a in amount(), b in amount(), c in amount(), d in amount())| {
        let order = Sale { goods: vec![(SoldAs::Classes, a), (SoldAs::Retail, b)], tax: c, tips: d };
        let parts = RefundParts {
            sold: SoldAs::Courses, tax: a, unearned: b, earned: c,
        };
        for posting in [sale(&order), refund(&[parts], a, Tender::Check), fee(a, b), payout(c)] {
            let Some(entry) = posting.unwrap() else { continue };
            let back = entry.reversed();
            let both = entry.lines().iter().chain(back.lines()).cloned();
            prop_assert_eq!(Cents::sum(back.lines().iter().map(|line| line.amount)), Ok(Cents::ZERO));
            prop_assert_eq!(BalancedEntry::new(EntryKind::Adjustment, both), Ok(None));
        }
    });
}
