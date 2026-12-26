//! A made-up year of 300 members, with the billing job and the job that earns running each day.
//! Cards are declined, members freeze and leave, and on some days no job runs at all.

use std::collections::BTreeMap;

use super::*;
use crate::books::{self, Account, SoldAs, Tender};
use crate::payment::{Closed, PaymentEvent, PaymentState, PaymentStep, Shown};

const MEMBERS: u32 = 300;
const DAYS: u32 = 365;

/// Numbers that look random and are the same each time.
struct Dice(u64);

impl Dice {
    /// From zero up to, and without, `sides`.
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u32::try_from(self.0.checked_rem(u64::from(sides)).unwrap()).unwrap()
    }
}

struct Period {
    price: Cents,
    paid: Days,
    freeze: Option<Days>,
    made_up: Option<Days>,
    written: Cents,
}

struct Due {
    days: Days,
    first_try: Timestamp,
    tries: u32,
    next_try: Timestamp,
}

struct Member {
    facts: BillingFacts,
    price: Cents,
    joined: Date,
    due: Option<Due>,
    paid: Vec<Period>,
    freeze: Option<Days>,
}

#[derive(Default)]
struct Ledger {
    balances: BTreeMap<Account, Cents>,
    charged: Cents,
}

impl Ledger {
    fn write(&mut self, posting: books::Posting) {
        let Some(entry) = posting.unwrap() else {
            return;
        };
        for line in entry.lines() {
            let balance = self.balances.entry(line.account.clone()).or_default();
            *balance = balance.plus(line.amount).unwrap();
        }
    }

    fn balance(&self, account: &Account) -> Cents {
        self.balances.get(account).copied().unwrap_or_default()
    }
}

fn join(dice: &mut Dice, today: Date) -> Member {
    let every = match dice.roll(4) {
        0 => weeks(2),
        1 => BillingInterval::Years(NonZeroU8::MIN),
        _ => months(1),
    };
    Member {
        facts: BillingFacts {
            state: MembershipState::Active,
            rhythm: Rhythm::from_day(every, today),
            next_bill_on: today,
            end_on: None,
            not_before: None,
        },
        price: Cents::new(i64::from(dice.roll(20_000).saturating_add(1))).unwrap(),
        joined: today,
        due: None,
        paid: Vec::new(),
        freeze: None,
    }
}

impl Member {
    fn to(&mut self, event: MembershipEvent) {
        self.facts.state = self.facts.state.next(event).unwrap();
    }

    fn change_of_mind(&mut self, dice: &mut Dice, today: Date) {
        if let Some(freeze) = self.freeze.filter(|freeze| freeze.until <= today) {
            let last = self.paid.last_mut().unwrap();
            let next = after_freeze(self.facts.rhythm.every, last.paid, freeze);
            last.made_up = next.made_up;
            (self.facts.rhythm, self.facts.next_bill_on) = (next.rhythm, next.next_bill_on);
            self.freeze = None;
            self.to(MembershipEvent::Unfrozen);
        }
        if self.facts.state != MembershipState::Active || self.due.is_some() {
            return;
        }
        let once = self
            .paid
            .last()
            .is_some_and(|last| last.freeze.is_none() && today < last.paid.until);
        match dice.roll(400) {
            0 => {
                let end = end_after_cancel(self.facts.rhythm, self.facts.next_bill_on, None);
                self.facts.end_on = Some(end);
                self.to(MembershipEvent::Cancelled);
            }
            1 | 2 if once => {
                let freeze = days(today, plus_days(today, dice.roll(60).saturating_add(1)));
                self.paid.last_mut().unwrap().freeze = Some(freeze);
                self.freeze = Some(freeze);
                self.to(MembershipEvent::Frozen);
            }
            _ => {}
        }
    }

    fn bill(&mut self, today: Date, now: Timestamp) {
        match billing_step(&self.facts, today) {
            BillingStep::Bill(period) if self.due.is_none() => {
                self.facts.next_bill_on = period.until;
                self.due = Some(Due {
                    days: period,
                    first_try: now,
                    tries: 0,
                    next_try: now,
                });
            }
            BillingStep::End => self.to(MembershipEvent::Over),
            BillingStep::Wait | BillingStep::Bill(_) => {}
            step @ (BillingStep::BilledBefore(_) | BillingStep::AskFirst(_)) => {
                panic!("not in this year: {step:?}")
            }
        }
    }

    fn charge(&mut self, dice: &mut Dice, ledger: &mut Ledger, now: Timestamp) {
        let Some(due) = self.due.as_mut().filter(|due| due.next_try <= now) else {
            return;
        };
        due.tries = due.tries.saturating_add(1);
        if payment(dice) == PaymentState::Succeeded {
            let sold = books::Sale {
                goods: vec![(SoldAs::Memberships, self.price)],
                ..books::Sale::default()
            };
            ledger.write(books::sale(&sold));
            ledger.write(books::payment(Tender::Card, self.price));
            ledger.charged = ledger.charged.plus(self.price).unwrap();
            self.paid.push(Period {
                price: self.price,
                paid: due.days,
                freeze: None,
                made_up: None,
                written: Cents::ZERO,
            });
            self.due = None;
            self.to(MembershipEvent::Paid);
            return;
        }
        let policy = RetryPolicy::default();
        match after_failure(&policy, ChargeFailure::MayPass, due.first_try, due.tries) {
            Retry::At(next) => due.next_try = next,
            Retry::GiveUp => {
                self.due = None;
                self.to(MembershipEvent::TriesUsedUp);
            }
        }
    }

    fn earn(&mut self, ledger: &mut Ledger, today: Date) {
        for period in &mut self.paid {
            let used = days_of_use(period.paid, period.freeze, period.made_up);
            // While a freeze runs, its days to make up are not known, and none of them passes.
            if period.freeze.is_some_and(|freeze| freeze.until > today) {
                continue;
            }
            let earned = earned_before(period.price, &used, today);
            let more = still_to_earn(earned, period.written).unwrap();
            assert!(more >= Cents::ZERO, "earned less than before");
            ledger.write(books::earned(SoldAs::Memberships, more));
            period.written = earned;
        }
    }
}

/// One try: sometimes the answer is lost, and sometimes the card is declined.
fn payment(dice: &mut Dice) -> PaymentState {
    let truth = match dice.roll(5) {
        0 => Shown::Closed(Closed::Declined),
        _ => Shown::Succeeded,
    };
    let lost = (dice.roll(10) == 0).then_some(PaymentEvent::AnswerLost);
    let events = lost.into_iter().chain([PaymentEvent::Shows(truth)]);
    events.fold(PaymentState::Starting, |state, event| {
        match state.next(event).unwrap() {
            PaymentStep::To(next) => next,
            step @ (PaymentStep::Same | PaymentStep::LateMoney) => panic!("{step:?}"),
        }
    })
}

/// Each day since joining belongs to exactly one period, a freeze, or a time without one.
fn check_no_day_twice(member: &Member) {
    let mut next = member.joined;
    for period in &member.paid {
        for used in days_of_use(period.paid, period.freeze, period.made_up) {
            assert!(used.from >= next, "a day was sold twice");
            next = used.until;
        }
    }
    let whole = member.paid.iter().all(|period| period.freeze.is_none());
    if whole {
        let gaps = member
            .paid
            .windows(2)
            .filter(|two| two[0].paid.until != two[1].paid.from);
        assert_eq!(gaps.count(), 0, "a day was never sold");
    }
}

fn check_books(members: &[Member], ledger: &Ledger) {
    let left = members.iter().flat_map(|member| &member.paid);
    let left = Cents::sum(left.map(|period| period.price.minus(period.written).unwrap())).unwrap();
    let owed = ledger.balance(&Account::DeferredRevenue).negated();
    assert_eq!(owed, left);
    let earned = ledger.balance(&Account::RevenueMemberships).negated();
    assert_eq!(earned.plus(owed), Ok(ledger.charged));
    assert_eq!(ledger.balance(&Account::ProviderClearing), ledger.charged);
    assert_eq!(ledger.balance(&Account::Receivable), Cents::ZERO);
    assert_eq!(
        Cents::sum(ledger.balances.values().copied()),
        Ok(Cents::ZERO)
    );
}

#[test]
fn a_year_of_300_members_has_no_gap_no_double_and_balanced_books() {
    let mut dice = Dice(20_270_101);
    let mut ledger = Ledger::default();
    let start = date(2027, 1, 1);
    let noon: Timestamp = "2027-01-01T17:00:00Z".parse().unwrap();
    let mut members: Vec<Member> = Vec::new();
    for passed in 0..DAYS {
        let today = plus_days(start, passed);
        let now = after(noon, SignedDuration::from_hours(i64::from(passed) * 24));
        if passed < 60 {
            members.extend((0..MEMBERS / 60).map(|_| join(&mut dice, today)));
        }
        // On some days nothing runs, and the next day makes up for it.
        if dice.roll(20) == 0 {
            continue;
        }
        for member in &mut members {
            member.change_of_mind(&mut dice, today);
            member.bill(today, now);
            member.charge(&mut dice, &mut ledger, now);
            member.earn(&mut ledger, today);
        }
        check_books(&members, &ledger);
    }
    members.iter().for_each(check_no_day_twice);
    let count = |state| {
        members
            .iter()
            .filter(|member| member.facts.state == state)
            .count()
    };
    assert!(count(MembershipState::Active) > 50);
    assert!(count(MembershipState::Ended) > 5 && count(MembershipState::PastDue) > 0);
    assert!(
        members
            .iter()
            .any(|m| m.paid.iter().any(|p| p.made_up.is_some()))
    );
}
