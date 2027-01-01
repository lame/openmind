use std::collections::BTreeSet;
use std::rc::Rc;

use futures_executor::block_on;
use openmind_core::money::{Cents, Money};
use openmind_core::payment::{
    Closed, PaymentEvent, PaymentState, PaymentStep, RefundState, Settle, Shown, settle,
};
use openmind_ports::ambient::Clock;
use openmind_ports::http::NoAnswer;
use openmind_ports::payments::{
    CardHere, DeclineReason, MethodKind, MoneyMove, Moved, PayHow, PaymentOf, WaitsFor,
};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer, answer_with};
use openmind_testkit::stripe::{
    CAREFUL_BANK, EMPTY_CARD, FakeStripe, GOOD_CARD, LANDS_AFTER, LATE_CARD, Mishap, STOLEN_CARD,
    TypedIn,
};

use super::*;

const SECRET: &str = "whsec_example";

struct Scene {
    clock: Rc<SetClock>,
    fake: Rc<FakeStripe>,
    stripe: Rc<dyn Payments>,
}

fn connect(clock: &Rc<SetClock>, http: Rc<dyn openmind_ports::http::Http>) -> Rc<dyn Payments> {
    let outside = Outside {
        http,
        clock: Rc::<SetClock>::clone(clock),
        pause: Rc::<SetClock>::clone(clock),
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    };
    let secret = |text: &str| Secret::new(text.to_owned());
    StripeAccounts::new(outside).open(AccountAccess {
        key: secret("rk_test_example"),
        news_secret: Some(secret(SECRET)),
    })
}

fn clock() -> Rc<SetClock> {
    Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()))
}

fn scene(mishaps: &[Mishap]) -> Scene {
    let clock = clock();
    let fake = FakeStripe::new(Rc::clone(&clock), mishaps.iter().copied());
    let fake = Rc::new(fake);
    let stripe = connect(&clock, Rc::<FakeStripe>::clone(&fake));
    Scene {
        clock,
        fake,
        stripe,
    }
}

fn ask(how: PayHow) -> PaymentAsk {
    PaymentAsk {
        payment: Id::example(1),
        money: Money {
            amount: Cents::new(2_500).unwrap(),
            currency: "USD".parse().unwrap(),
        },
        how,
    }
}

fn form() -> PaymentAsk {
    ask(PayHow::Form { customer: None })
}

fn saved(card: &str) -> PaymentAsk {
    ask(PayHow::Saved {
        customer: "cus_1".parse().unwrap(),
        method: card.parse().unwrap(),
    })
}

fn done<T: std::fmt::Debug>(written: Written<T>) -> T {
    match written {
        Written::Done(value) => value,
        other @ (Written::Maybe(_) | Written::Not(_)) => panic!("{other:?}"),
    }
}

#[test]
fn a_person_pays_in_the_form() {
    let scene = scene(&[]);
    let started = done(block_on(scene.stripe.start(&form())));
    assert_eq!(started.shown, Shown::NeedsClient);
    assert_eq!(started.client_secret.unwrap().reveal(), "pi_000_secret");
    assert!(scene.fake.fills_in("pi_000", GOOD_CARD));
    let paid = block_on(scene.stripe.look(&started.payment)).unwrap();
    assert_eq!((paid.shown, paid.decline), (Shown::Succeeded, None));
    assert_eq!(paid.client_secret, None);
    assert_eq!(paid.ours, Some(Id::example(1)));
    assert_eq!(paid.money, form().money);
}

#[test]
fn after_a_declined_card_the_form_takes_another() {
    let scene = scene(&[]);
    let started = done(block_on(scene.stripe.start(&form())));
    assert!(!scene.fake.fills_in("pi_000", EMPTY_CARD));
    let declined = block_on(scene.stripe.look(&started.payment)).unwrap();
    assert_eq!(declined.shown, Shown::NeedsClient);
    assert_eq!(declined.decline.unwrap().reason, DeclineReason::MayPass);
    assert!(scene.fake.fills_in("pi_000", GOOD_CARD));
    let paid = block_on(scene.stripe.look(&started.payment)).unwrap();
    assert_eq!((paid.shown, paid.decline), (Shown::Succeeded, None));
}

#[test]
fn a_declined_card_says_why_and_stays_open_until_it_is_cancelled() {
    for (card, reason) in [
        (EMPTY_CARD, DeclineReason::MayPass),
        (STOLEN_CARD, DeclineReason::Final),
        (CAREFUL_BANK, DeclineReason::NeedsPerson),
    ] {
        let scene = scene(&[]);
        let seen = done(block_on(scene.stripe.start(&saved(card))));
        assert_eq!(seen.shown, Shown::NeedsClient);
        assert_eq!(seen.decline.unwrap().reason, reason, "{card}");
        assert_eq!(scene.fake.open(), 1);
        let closed = done(block_on(scene.stripe.cancel(&seen.payment)));
        assert_eq!(closed.shown, Shown::Closed(Closed::Declined));
        assert_eq!(scene.fake.open(), 0);
    }
}

#[test]
fn cancelling_what_was_paid_just_before_says_that_it_was_paid() {
    let scene = scene(&[]);
    let started = done(block_on(scene.stripe.start(&form())));
    assert!(scene.fake.fills_in("pi_000", GOOD_CARD));
    let seen = done(block_on(scene.stripe.cancel(&started.payment)));
    assert_eq!(seen.shown, Shown::Succeeded);
}

/// What the effect for a payment does with one answer.
fn hear(scene: &Scene, answer: Written<PaymentSeen>) -> Option<PaymentEvent> {
    match answer {
        Written::Done(seen) if seen.shown == Shown::NeedsClient && seen.decline.is_some() => {
            let closed = block_on(scene.stripe.cancel(&seen.payment));
            match closed {
                Written::Done(seen) => Some(PaymentEvent::Shows(seen.shown)),
                Written::Maybe(_) | Written::Not(_) => None,
            }
        }
        Written::Done(seen) => Some(PaymentEvent::Shows(seen.shown)),
        Written::Maybe(_) => Some(PaymentEvent::AnswerLost),
        Written::Not(_) => None,
    }
}

/// Goes on every quarter of an hour until the payment is settled, as the effect runner does.
fn charge_until_settled(scene: &Scene, ask: &PaymentAsk) -> PaymentState {
    let first_sent = scene.clock.now();
    let mut state = PaymentState::Starting;
    for _ in 0..20 {
        let event = match settle(first_sent, scene.clock.now()) {
            Settle::SendAgain => {
                let answer = block_on(scene.stripe.start(ask));
                hear(scene, answer)
            }
            Settle::LookUp => match block_on(scene.stripe.find(&ask.payment, first_sent)) {
                Ok(Some(seen)) if seen.shown == Shown::NeedsClient => {
                    let closed = block_on(scene.stripe.cancel(&seen.payment));
                    hear(scene, closed)
                }
                Ok(Some(seen)) => Some(PaymentEvent::Shows(seen.shown)),
                Ok(None) => Some(PaymentEvent::Shows(Shown::Unknown)),
                Err(_) => None,
            },
        };
        if let Some(PaymentStep::To(next)) = event.map(|event| state.next(event).unwrap()) {
            state = next;
        }
        if !state.is_open() {
            break;
        }
        scene.clock.pass(SignedDuration::from_mins(15));
    }
    state
}

/// Every way in which the first five requests can go wrong, for a card that works and one that
/// does not: 2,048 in all.
#[test]
fn whatever_is_lost_a_member_pays_once_or_not_at_all_and_we_know_which() {
    let kinds = [
        Mishap::None,
        Mishap::LoseRequest,
        Mishap::LoseAnswer,
        Mishap::Fail,
    ];
    for number in 0..1_024_usize {
        let mishaps: Vec<_> = (0..5)
            .map(|place| kinds[(number >> (2 * place)) & 3])
            .collect();
        for card in [GOOD_CARD, EMPTY_CARD] {
            let scene = scene(&mishaps);
            scene.fake.sells_elsewhere();
            let state = charge_until_settled(&scene, &saved(card));
            let paid = scene.fake.paid();
            let expected = match paid {
                0 => [PaymentState::Failed, PaymentState::Cancelled],
                _ => [PaymentState::Succeeded; 2],
            };
            assert!(expected.contains(&state), "{card} {mishaps:?}: {state:?}");
            assert!(paid <= usize::from(card == GOOD_CARD), "{mishaps:?}");
            // The sale from elsewhere is still open. Ours is not.
            assert_eq!(scene.fake.open(), 1, "{card} {mishaps:?}");
        }
    }
}

#[test]
fn a_lost_payment_is_found_among_many_and_only_by_its_own_number() {
    let scene = scene(&[]);
    let sent = scene.clock.now();
    done(block_on(scene.stripe.start(&form())));
    for _ in 0..5 {
        scene.fake.sells_elsewhere();
    }
    let find = |number| block_on(scene.stripe.find(&Id::example(number), sent)).unwrap();
    assert_eq!(find(1).unwrap().payment.as_str(), "pi_000");
    assert_eq!(find(2), None);
}

#[test]
fn a_refund_whose_answer_is_lost_is_paid_back_once() {
    let scene = scene(&[Mishap::None, Mishap::None, Mishap::LoseAnswer]);
    let paid = done(block_on(scene.stripe.start(&saved(GOOD_CARD))));
    let ask = RefundAsk {
        refund: Id::example(1),
        payment: paid.payment,
        amount: Cents::new(1_000).unwrap(),
    };
    let refund = done(block_on(scene.stripe.refund(&ask)));
    assert_eq!(done(block_on(scene.stripe.refund(&ask))), refund);
    assert_eq!(scene.fake.refunded(), 1_000);
    assert_eq!(refund.state, RefundState::Succeeded);
    assert_eq!(refund.ours, Some(Id::example(1)));
    assert_eq!(
        block_on(scene.stripe.look_refund(&refund.refund)),
        Ok(refund.clone())
    );
    let all = |payment| block_on(scene.stripe.refunds_of(payment));
    assert_eq!(all(&ask.payment), Ok(vec![refund]));
    assert_eq!(all(&"pi_999".parse().unwrap()), Ok(Vec::new()));
}

#[test]
fn a_card_is_saved_seen_and_removed() {
    let Scene { fake, stripe, .. } = scene(&[]);
    let customer = done(block_on(stripe.customer(&Id::example(1), "one")));
    let again = |once| done(block_on(stripe.customer(&Id::example(1), once)));
    assert_eq!(again("one"), customer);
    assert_ne!(again("two"), customer, "someone who was forgotten");
    let secret = done(block_on(stripe.save_method(&customer)));
    assert_eq!(secret.reveal(), "seti_cus_000_secret");
    fake.saves_card(customer.as_str());
    let methods = block_on(stripe.methods(&customer)).unwrap();
    let kind = MethodKind::Card {
        year: 2030,
        month: 12,
    };
    assert_eq!((methods[0].kind, methods[0].last4.as_str()), (kind, "4242"));
    let card = &methods[0].method;
    // The second time it is gone already, which is as good.
    done(block_on(stripe.remove_method(card)));
    done(block_on(stripe.remove_method(card)));
    assert_eq!(block_on(stripe.methods(&customer)), Ok(Vec::new()));
    let unknown = "pm_9".parse().unwrap();
    let answer = block_on(stripe.remove_method(&unknown));
    assert!(matches!(answer, Written::Not(fault) if fault.kind == FaultKind::NotFound));
}

#[test]
fn a_customer_is_removed_with_their_cards() {
    let Scene { fake, stripe, .. } = scene(&[]);
    let customer = done(block_on(stripe.customer(&Id::example(1), "once-1")));
    fake.saves_card(customer.as_str());
    done(block_on(stripe.remove_customer(&customer)));
    assert_eq!((fake.customers(), fake.cards()), (0, 0));
    // The second time it is gone already, which is as good.
    done(block_on(stripe.remove_customer(&customer)));
}

#[test]
fn removing_a_customer_sends_a_delete_and_a_missing_one_is_gone() {
    let customer = "cus_1".parse().unwrap();
    let clock = clock();
    let http = Rc::new(ScriptedHttp::new(
        Rc::clone(&clock),
        [
            answer(200, r#"{"id":"cus_1","deleted":true}"#),
            answer(404, r#"{"error":{"code":"resource_missing"}}"#),
            Err(NoAnswer::ConnectionLost),
        ],
    ));
    let stripe = connect(&clock, Rc::<ScriptedHttp>::clone(&http));
    assert_eq!(
        block_on(stripe.remove_customer(&customer)),
        Written::Done(())
    );
    let (request, _) = &http.sent()[0];
    assert_eq!(request.method, Method::Delete);
    assert_eq!(
        request.url.as_str(),
        "https://api.stripe.com/v1/customers/cus_1"
    );
    assert_eq!(
        block_on(stripe.remove_customer(&customer)),
        Written::Done(())
    );
    let lost = block_on(stripe.remove_customer(&customer));
    assert!(matches!(lost, Written::Maybe(fault) if fault.kind == FaultKind::Down));
}

#[test]
fn a_first_payment_can_keep_the_card() {
    let stripe = scene(&[]).stripe;
    let customer = done(block_on(stripe.customer(&Id::example(1), "one")));
    let ask = ask(PayHow::FormAndKeep { customer });
    assert_eq!(done(block_on(stripe.start(&ask))).shown, Shown::NeedsClient);
}

/// Turns every page of the balance.
fn all_moves(scene: &Scene) -> Vec<MoneyMove> {
    let now = scene.clock.now();
    let mut ask = MovesAsk {
        from: now.saturating_sub(SignedDuration::from_hours(1)).unwrap(),
        until: now.saturating_add(SignedDuration::from_hours(1)).unwrap(),
        after: None,
    };
    let mut all = Vec::new();
    loop {
        let page = block_on(scene.stripe.moves(&ask)).unwrap();
        all.extend(page.moves);
        match page.next {
            Some(next) => ask.after = Some(next),
            None => return all,
        }
    }
}

#[test]
fn everything_that_moved_in_the_balance_is_read_once() {
    let scene = scene(&[]);
    let paid = done(block_on(scene.stripe.start(&saved(GOOD_CARD)))).payment;
    let refund = RefundAsk {
        refund: Id::example(1),
        payment: paid.clone(),
        amount: Cents::new(500).unwrap(),
    };
    done(block_on(scene.stripe.refund(&refund)));
    scene.fake.disputes("pi_000", -2_000);
    // The first second of 8 January 2027.
    scene.fake.pays_out(1_000, 1_799_366_400);
    scene.fake.invents("moon_tax");
    let seen = all_moves(&scene);
    let facts = seen.iter().map(|one| {
        let fees = (one.processing_fee.get(), one.platform_fee.get());
        (one.what.clone(), one.money.amount.get(), fees)
    });
    let payout = Moved::Payout {
        payout: "po_1".parse().unwrap(),
        arrives_on: "2027-01-08".parse().unwrap(),
        is_return: false,
    };
    let of = PaymentOf {
        payment: Some(paid.clone()),
        ours: Some(Id::example(1)),
    };
    let refunded = Moved::Refund {
        of: PaymentOf {
            ours: None,
            ..of.clone()
        },
        refund: Some("re_000".parse().unwrap()),
        ours: Some(Id::example(1)),
    };
    let expected = [
        (Moved::Other(SafeCode::read("moon_tax")), -1, (0, 0)),
        (payout, -1_000, (0, 0)),
        (Moved::Dispute(Some(paid)), -2_000, (1_500, 0)),
        (refunded, -500, (0, 0)),
        (Moved::Payment(of), 2_500, (50, 9)),
    ];
    assert_eq!(facts.collect::<Vec<_>>(), expected);
}

fn look(reply: Reply) -> Result<PaymentSeen, ServiceFault> {
    let clock = clock();
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), vec![reply; 5]));
    let stripe = connect(&clock, http);
    block_on(stripe.look(&"pi_1".parse().unwrap()))
}

#[test]
fn what_we_do_not_know_is_never_taken_for_something_else() {
    for status in ["requires_capture", "on_hold"] {
        let body = format!(r#"{{"id":"pi_1","amount":1,"currency":"usd","status":"{status}"}}"#);
        let fault = look(answer(200, &body)).unwrap_err();
        assert_eq!(fault.kind, FaultKind::ChangedFormat, "{status}");
    }
    for (status, expected) in [
        (401, FaultKind::SignIn),
        (404, FaultKind::NotFound),
        (409, FaultKind::RateLimited),
    ] {
        let fault = look(answer(status, r#"{"error":{"code":"a_code"}}"#)).unwrap_err();
        assert_eq!(fault.kind, expected);
        assert_eq!(fault.code, SafeCode::read("a_code"));
    }
}

#[test]
fn a_request_carries_the_key_the_version_and_our_own_number() {
    let clock = clock();
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), []));
    let stripe = connect(&clock, Rc::<ScriptedHttp>::clone(&http));
    assert!(matches!(block_on(stripe.start(&form())), Written::Maybe(_)));
    let (request, _) = &http.sent()[0];
    let header = |wanted| {
        let found = request.headers.iter().find(|(name, _)| *name == wanted);
        found.unwrap().1.reveal().to_owned()
    };
    assert_eq!(header("authorization"), "Bearer rk_test_example");
    assert_eq!(header("stripe-version"), VERSION);
    assert_eq!(header("idempotency-key"), form().payment.as_str());
    let body = String::from_utf8(request.body.clone().unwrap().bytes).unwrap();
    let expected = format!(
        "amount=2500&currency=usd&metadata%5Bopenmind_payment%5D={}&automatic_payment_methods%5Benabled%5D=true",
        form().payment
    );
    assert_eq!(body, expected);
    let access = AccountAccess {
        key: Secret::new("rk_test_example".to_owned()),
        news_secret: None,
    };
    assert!(!format!("{access:?}").contains("rk_test"));
}

const BODY: &str = r#"{"type":"payment_intent.succeeded","data":{"object":{"id":"pi_1"}}}"#;
/// Of `1799161200.` and `BODY`, with `SECRET`.
const SENT: i64 = 1_799_161_200;
const SIGNATURE: &str = "5a9a24778d1990152594e040f6b03a3ccb76d0b4c6764b147a351565f92ac7ae";

#[test]
fn news_counts_only_when_stripe_signed_it_a_moment_ago() {
    let stripe = scene(&[]).stripe;
    let read = |header: &str, body: &str, late: i64| {
        let now = Timestamp::from_second(SENT.saturating_add(late)).unwrap();
        stripe.read_notice(header, body.as_bytes(), now)
    };
    let header = format!("t=1799161200,v1=00,v1={SIGNATURE},v0=x");
    let payment = PaymentNotice::Payment("pi_1".parse().unwrap());
    assert_eq!(read(&header, BODY, 300), Ok(payment));
    for (header, body, late) in [
        (header.as_str(), BODY, 301),
        (&header, "{}", 0),
        (&header.replace("t=1799161200", "t=1799161201"), BODY, 0),
        (&header.replace("v1=", "v0="), BODY, 0),
        ("", BODY, 0),
    ] {
        assert_eq!(read(header, body, late), Err(NotGenuine));
    }
}

#[test]
fn a_key_is_tried_for_every_right_we_need() {
    for name in [
        "payment_intents",
        "refunds",
        "customers",
        "payment_methods",
        "setup_intents",
        "balance_transactions",
        "confirmation_tokens",
    ] {
        let Scene { fake, stripe, .. } = scene(&[]);
        assert_eq!(block_on(stripe.try_out()), Ok(()));
        fake.closes(name);
        let fault = block_on(stripe.try_out()).unwrap_err();
        assert_eq!(fault.kind, FaultKind::SignIn, "{name}");
    }
}

#[test]
fn the_news_are_asked_for_once_though_the_answer_was_lost() {
    let Scene { fake, stripe, .. } = scene(&[Mishap::LoseAnswer]);
    let address = "https://studio.example/hooks/con_1";
    let asked = block_on(stripe.send_news_to(address, "eff_1"));
    assert_eq!(
        asked,
        Written::Done(Secret::new("whsec_example_1".to_owned()))
    );
    assert_eq!(fake.webhooks(), [address]);
    let near = block_on(stripe.send_news_to("http://localhost:8787/hooks/con_1", "eff_2"));
    assert!(matches!(near, Written::Not(fault) if fault.kind == FaultKind::Refused));
}

#[test]
fn the_address_of_stripe_is_one() {
    assert_eq!(Url::parse(LIVE), Some(Url::fixed(LIVE)));
}

fn typed(token: &str, keep_for: Option<&str>) -> (PaymentAsk, CardHere) {
    let how = PayHow::Here {
        customer: keep_for.map(|customer| customer.parse().unwrap()),
        keeps: keep_for.is_some(),
    };
    (ask(how), CardHere::Typed(token.parse().unwrap()))
}

/// Makes the payment, and then asks the card for the money.
fn takes(scene: &Scene, (ask, card): &(PaymentAsk, CardHere)) -> Written<PaymentSeen> {
    let PayHow::Here { keeps, .. } = ask.how else {
        panic!("not in the box");
    };
    let made = done(block_on(scene.stripe.start(ask)));
    assert_eq!((made.waits_for, made.decline), (Some(WaitsFor::Card), None));
    block_on(scene.stripe.take(&ask.payment, &made.payment, card, keeps))
}

#[test]
fn only_our_key_confirms_what_was_typed_on_a_website() {
    let scene = scene(&[]);
    let paid = done(takes(&scene, &typed("ctoken_good", Some("cus_000"))));
    assert_eq!((paid.shown, paid.waits_for), (Shown::Succeeded, None));
    assert_eq!(scene.fake.cards(), 1);
    let mut second = typed("ctoken_empty", None);
    second.0.payment = Id::example(2);
    let declined = done(takes(&scene, &second));
    assert_eq!(declined.waits_for, Some(WaitsFor::Card));
    assert_eq!(declined.decline.unwrap().reason, DeclineReason::MayPass);
    // With the public key and the secret of the payment, a script gets nowhere.
    assert!(!scene.fake.fills_in(declined.payment.as_str(), GOOD_CARD));
}

#[test]
fn after_the_bank_has_checked_someone_we_confirm_once_more() {
    let scene = scene(&[Mishap::None, Mishap::None, Mishap::LoseAnswer]);
    let ask = typed("ctoken_careful", None);
    assert!(matches!(
        takes(&scene, &ask),
        Written::Maybe(_) | Written::Done(_)
    ));
    let waits = done(takes(&scene, &ask));
    assert_eq!(waits.waits_for, Some(WaitsFor::Bank));
    assert!(waits.client_secret.is_some());
    scene.fake.bank_checks(waits.payment.as_str(), true);
    assert_eq!(scene.fake.paid(), 0);
    let again = || {
        let now = scene.clock.now();
        let again = scene
            .stripe
            .confirm_again(&ask.0.payment, &waits.payment, now);
        block_on(again)
    };
    assert_eq!(done(again()).shown, Shown::Succeeded);
    assert_eq!(done(again()).shown, Shown::Succeeded);
    assert_eq!(scene.fake.paid(), 1);
}

/// A try-out studio keeps it, because the platform may start the studio anew at any time.
#[test]
fn what_it_knows_can_be_kept_as_text() {
    let before = scene(&[]);
    let paid = typed("ctoken_good", Some("cus_000"));
    let seen = done(takes(&before, &paid));
    let mut waiting = typed("ctoken_careful", None);
    waiting.0.payment = Id::example(2);
    let waits = done(takes(&before, &waiting));

    let after = scene(&[]);
    assert!(!after.fake.recall("{}"));
    assert!(after.fake.recall(&before.fake.known().unwrap()));
    assert_eq!(after.fake.known(), before.fake.known());
    assert_eq!((after.fake.paid(), after.fake.cards()), (1, 1));
    // The same request again gets the same answer, and is not paid twice.
    assert_eq!(done(takes(&after, &paid)).payment, seen.payment);
    assert_eq!(after.fake.paid(), 1);
    after.fake.bank_checks(waits.payment.as_str(), true);
    let now = after.clock.now();
    let again = after
        .stripe
        .confirm_again(&waiting.0.payment, &waits.payment, now);
    assert_eq!(done(block_on(again)).shown, Shown::Succeeded);
}

#[test]
fn a_page_takes_the_four_made_up_cards_for_a_payment() {
    let ours = Id::<Payment>::example(1);
    for (card, wanted) in [
        (GOOD_CARD, TypedIn::Taken),
        (EMPTY_CARD, TypedIn::Declined),
        (CAREFUL_BANK, TypedIn::BankAsks),
        (LATE_CARD, TypedIn::OnItsWay(Some(ours.as_str().to_owned()))),
    ] {
        let scene = scene(&[]);
        let started = done(block_on(scene.stripe.start(&form())));
        let secret = started.client_secret.unwrap();
        assert_eq!(scene.fake.types_in(secret.reveal(), card), wanted, "{card}");
    }
}

#[test]
fn a_page_takes_the_four_made_up_cards_to_save_a_card() {
    for (card, saves, wanted) in [
        (GOOD_CARD, true, TypedIn::Taken),
        (LATE_CARD, true, TypedIn::Taken),
        (EMPTY_CARD, false, TypedIn::Declined),
        (CAREFUL_BANK, false, TypedIn::BankAsks),
    ] {
        let scene = scene(&[]);
        let customer = done(block_on(scene.stripe.customer(&Id::example(1), "one")));
        let secret = done(block_on(scene.stripe.save_method(&customer)));
        assert_eq!(secret.reveal(), "seti_cus_000_secret");
        assert_eq!(scene.fake.types_in(secret.reveal(), card), wanted, "{card}");
        assert_eq!(scene.fake.cards() == 1, saves, "{card}");
    }
}

#[test]
fn a_page_closes_the_form_for_a_manual_sale_and_for_one_it_does_not_know() {
    let scene = scene(&[]);
    let manual = typed("ctoken_good", None);
    let made = done(block_on(scene.stripe.start(&manual.0)));
    let secret = made.client_secret.unwrap();
    assert_eq!(
        scene.fake.types_in(secret.reveal(), GOOD_CARD),
        TypedIn::Closed
    );
    for unknown in ["pi_999_secret", "pi_000", "seti_nobody_secret"] {
        assert_eq!(
            scene.fake.types_in(unknown, GOOD_CARD),
            TypedIn::Closed,
            "{unknown}"
        );
    }
    assert_eq!(scene.fake.paid(), 0);
}

#[test]
fn the_late_card_is_on_its_way_and_lands_after_a_quarter_of_a_minute() {
    let scene = scene(&[]);
    let started = done(block_on(scene.stripe.start(&form())));
    let secret = started.client_secret.clone().unwrap();
    let ours = Id::<Payment>::example(1);
    let wanted = TypedIn::OnItsWay(Some(ours.as_str().to_owned()));
    assert_eq!(scene.fake.types_in(secret.reveal(), LATE_CARD), wanted);
    assert_eq!((scene.fake.open(), scene.fake.paid()), (0, 0));
    let waiting = block_on(scene.stripe.look(&started.payment)).unwrap();
    assert_eq!(waiting.shown, Shown::Processing);
    // It cannot be cancelled while the money is on its way.
    let closed = done(block_on(scene.stripe.cancel(&started.payment)));
    assert_eq!(closed.shown, Shown::Processing);
    scene.clock.pass(SignedDuration::from_secs(LANDS_AFTER));
    let paid = block_on(scene.stripe.look(&started.payment)).unwrap();
    assert_eq!(paid.shown, Shown::Succeeded);
    assert_eq!(scene.fake.paid(), 1);
    assert_eq!(scene.fake.balance(), 2_500 - 59);
}

#[test]
fn the_late_card_lands_also_after_what_it_knows_is_kept() {
    let before = scene(&[]);
    let customer = done(block_on(before.stripe.customer(&Id::example(1), "one")));
    let keep = ask(PayHow::FormAndKeep { customer });
    let started = done(block_on(before.stripe.start(&keep)));
    let secret = started.client_secret.clone().unwrap();
    assert!(matches!(
        before.fake.types_in(secret.reveal(), LATE_CARD),
        TypedIn::OnItsWay(Some(_))
    ));
    let after = scene(&[]);
    assert!(after.fake.recall(&before.fake.known().unwrap()));
    after.clock.pass(SignedDuration::from_secs(LANDS_AFTER));
    let paid = block_on(after.stripe.look(&started.payment)).unwrap();
    assert_eq!(paid.shown, Shown::Succeeded);
    assert_eq!((after.fake.paid(), after.fake.cards()), (1, 1));
    assert_eq!(after.fake.balance(), 2_500 - 59);
}

#[test]
fn text_written_without_the_arrival_is_still_read() {
    let before = scene(&[]);
    let started = done(block_on(before.stripe.start(&form())));
    let secret = started.client_secret.clone().unwrap();
    assert!(matches!(
        before.fake.types_in(secret.reveal(), LATE_CARD),
        TypedIn::OnItsWay(_)
    ));
    let known = before.fake.known().unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&known).unwrap();
    if let Some(sales) = value
        .get_mut("sales")
        .and_then(serde_json::Value::as_array_mut)
    {
        for sale in sales {
            if let Some(sale) = sale.as_object_mut() {
                sale.remove("arrives_at");
            }
        }
    }
    let old = value.to_string();
    assert!(!old.contains("arrives_at"));
    let after = scene(&[]);
    assert!(after.fake.recall(&old));
    after
        .clock
        .pass(SignedDuration::from_secs(LANDS_AFTER.saturating_mul(2)));
    let waiting = block_on(after.stripe.look(&started.payment)).unwrap();
    assert_eq!(waiting.shown, Shown::Processing);
}

#[test]
fn the_made_up_bank_pays_a_page() {
    let scene = scene(&[]);
    let started = done(block_on(scene.stripe.start(&form())));
    let secret = started.client_secret.clone().unwrap();
    let careful = scene.fake.types_in(secret.reveal(), CAREFUL_BANK);
    assert_eq!(careful, TypedIn::BankAsks);
    scene.fake.bank_checks(started.payment.as_str(), false);
    assert_eq!(scene.fake.paid(), 0);
    let showed = block_on(scene.stripe.look(&started.payment)).unwrap();
    assert_eq!(showed.waits_for, Some(WaitsFor::Card));
    let again = scene.fake.types_in(secret.reveal(), CAREFUL_BANK);
    assert_eq!(again, TypedIn::BankAsks);
    scene.fake.bank_checks(started.payment.as_str(), true);
    assert_eq!(scene.fake.paid(), 1);
    let paid = block_on(scene.stripe.look(&started.payment)).unwrap();
    assert_eq!(paid.shown, Shown::Succeeded);
}

#[test]
fn the_made_up_bank_saves_a_card() {
    let scene = scene(&[]);
    let customer = done(block_on(scene.stripe.customer(&Id::example(1), "one")));
    let save = done(block_on(scene.stripe.save_method(&customer)));
    let careful = scene.fake.types_in(save.reveal(), CAREFUL_BANK);
    assert_eq!(careful, TypedIn::BankAsks);
    scene.fake.bank_checks("seti_cus_000", false);
    assert_eq!(scene.fake.cards(), 0);
    scene.fake.bank_checks("seti_cus_000", true);
    assert_eq!(scene.fake.cards(), 1);
    scene.fake.bank_checks("seti_cus_999", true);
    assert_eq!(scene.fake.cards(), 1);
    // Anyone may ask for this, so it has an end.
    for _ in 0..19 {
        scene.fake.bank_checks("seti_cus_000", true);
    }
    let full = scene.fake.types_in(save.reveal(), GOOD_CARD);
    scene.fake.bank_checks("seti_cus_000", true);
    assert_eq!((full, scene.fake.cards()), (TypedIn::Closed, 20));
}

/// The studio's database takes no text without end.
#[test]
fn what_is_long_over_is_forgotten_and_no_number_comes_twice() {
    let scene = scene(&[]);
    let sells = |number: u8, token: &str| {
        let mut wanted = typed(token, None);
        wanted.0.payment = Id::example(number);
        done(takes(&scene, &wanted)).payment
    };
    let open = sells(1, "ctoken_careful");
    let old = sells(2, "ctoken_good");
    let new = sells(3, "ctoken_good");
    scene.fake.forgets_old(1);
    let looks = |payment| block_on(scene.stripe.look(payment));
    assert!(looks(&open).is_ok());
    assert!(looks(&old).is_err());
    assert!(looks(&new).is_err());
    let later = sells(4, "ctoken_good");
    assert_eq!(later.as_str(), "pi_003");
    assert!(looks(&later).is_ok());
}

#[test]
fn money_moves_in_the_currency_of_the_sale() {
    let scene = scene(&[]);
    let mut wanted = typed("ctoken_good", None);
    wanted.0.money.currency = "EUR".parse().unwrap();
    done(takes(&scene, &wanted));
    let moves = all_moves(&scene);
    assert_ne!(moves, []);
    let in_euros = |one: &MoneyMove| one.money.currency == "EUR".parse().unwrap();
    assert!(moves.iter().all(in_euros), "{moves:?}");
}

#[test]
fn a_saved_card_or_one_to_keep_does_not_slip_in() {
    for token in ["ctoken_saved", "ctoken_keep"] {
        let scene = scene(&[]);
        let outcome = takes(&scene, &typed(token, None));
        assert!(matches!(outcome, Written::Not(_)), "{token}");
        assert_eq!(scene.fake.paid(), 0);
    }
}

/// A payment for the reader `tmr_000`, which does not show it yet.
fn for_the_reader(scene: &Scene) -> (ProviderReader, ProviderPayment) {
    let reader = scene.fake.sets_up_reader("Front desk").parse().unwrap();
    let made = done(block_on(scene.stripe.start(&ask(PayHow::Reader))));
    assert_eq!(made.waits_for, Some(WaitsFor::Reader));
    (reader, made.payment)
}

fn shows(scene: &Scene, reader: &ProviderReader, payment: &ProviderPayment) -> Written<OnReader> {
    let ours = Id::example(1);
    block_on(scene.stripe.show_on(reader, &ours, payment))
}

#[test]
fn a_card_is_held_to_the_reader() {
    let scene = scene(&[]);
    let (reader, payment) = for_the_reader(&scene);
    let look = || block_on(scene.stripe.look_at(&reader, &payment)).unwrap();
    assert_eq!(look().waits_for, Some(WaitsFor::Reader));
    assert!(!scene.fake.fills_in(payment.as_str(), GOOD_CARD));
    assert_eq!(done(shows(&scene, &reader, &payment)), OnReader::Shown);
    assert_eq!(done(shows(&scene, &reader, &payment)), OnReader::Shown);
    assert_eq!(look().waits_for, Some(WaitsFor::Card));
    assert!(scene.fake.taps(reader.as_str(), GOOD_CARD));
    assert_eq!((look().shown, look().waits_for), (Shown::Succeeded, None));
    let readers = block_on(scene.stripe.readers()).unwrap();
    let name = "Front desk".to_owned();
    let is_online = true;
    assert_eq!(
        readers,
        [ReaderSeen {
            reader,
            name,
            is_online
        }]
    );
}

#[test]
fn the_reader_lets_go_of_a_payment() {
    let scene = scene(&[]);
    let (reader, payment) = for_the_reader(&scene);
    let waits = || {
        let seen = block_on(scene.stripe.look_at(&reader, &payment)).unwrap();
        (seen.waits_for, seen.decline.is_some())
    };
    done(shows(&scene, &reader, &payment));
    scene.fake.stops_reader(reader.as_str());
    assert_eq!(waits(), (Some(WaitsFor::Reader), false));
    let second = self::scene(&[]);
    let (reader, payment) = for_the_reader(&second);
    done(shows(&second, &reader, &payment));
    assert!(!second.fake.taps(reader.as_str(), EMPTY_CARD));
    let seen = block_on(second.stripe.look_at(&reader, &payment)).unwrap();
    assert_eq!(seen.waits_for, Some(WaitsFor::Card));
    assert_eq!(seen.decline.unwrap().reason, DeclineReason::MayPass);
}

#[test]
fn a_reader_that_is_off_or_at_work_says_so() {
    let scene = scene(&[]);
    let (reader, payment) = for_the_reader(&scene);
    scene.fake.turns_reader(reader.as_str(), false);
    assert_eq!(done(shows(&scene, &reader, &payment)), OnReader::Off);
    scene.fake.turns_reader(reader.as_str(), true);
    scene.fake.uses_reader(reader.as_str());
    assert_eq!(done(shows(&scene, &reader, &payment)), OnReader::Busy);
    // What the reader does for someone else goes on.
    block_on(scene.stripe.take_off(&reader, &payment));
    let shown = scene.fake.on_reader(reader.as_str());
    assert_eq!(shown.as_deref(), Some("pi_elsewhere"));
}

#[test]
fn a_payment_is_taken_off_the_reader() {
    let scene = scene(&[]);
    let (reader, payment) = for_the_reader(&scene);
    done(shows(&scene, &reader, &payment));
    block_on(scene.stripe.take_off(&reader, &payment));
    assert_eq!(scene.fake.on_reader(reader.as_str()), None);
    assert_eq!(
        done(block_on(scene.stripe.cancel(&payment))).shown,
        Shown::Closed(Closed::GivenUp)
    );
}

#[test]
fn a_key_without_the_right_to_readers_is_still_good() {
    let scene = scene(&[]);
    let (reader, payment) = for_the_reader(&scene);
    scene.fake.closes("terminal");
    assert_eq!(block_on(scene.stripe.try_out()), Ok(()));
    let fault = block_on(scene.stripe.readers()).unwrap_err();
    assert_eq!((fault.kind, fault.status), (FaultKind::Refused, Some(403)));
    let refused = shows(&scene, &reader, &payment);
    assert!(matches!(refused, Written::Not(fault) if fault.kind == FaultKind::Refused));
}

#[test]
fn after_a_fault_that_stripe_repeats_only_a_form_is_asked_for_again() {
    let customer = || "cus_1".parse::<ProviderCustomer>().unwrap();
    let saved = PayHow::Saved {
        customer: customer(),
        method: "pm_1".parse().unwrap(),
    };
    let keep = PayHow::FormAndKeep {
        customer: customer(),
    };
    for (how, asked) in [(keep, 2), (saved, 1), (PayHow::Reader, 1)] {
        let clock = clock();
        let old = answer_with(500, &[("idempotent-replayed", "true")], "{}");
        let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), [old]));
        let stripe = connect(&clock, Rc::<ScriptedHttp>::clone(&http));
        let ask = PaymentAsk { how, ..form() };
        assert!(!matches!(block_on(stripe.start(&ask)), Written::Done(_)));
        let mut keys = BTreeSet::new();
        for (request, _) in http.sent() {
            let key = request
                .headers
                .iter()
                .find(|(name, _)| *name == "idempotency-key");
            keys.insert(key.unwrap().1.reveal().to_owned());
        }
        assert_eq!(keys.len(), asked, "{keys:?}");
    }
}
