//! Taking cards, with a made-up Stripe behind the real adapter.

use std::rc::Rc;

use async_trait::async_trait;
use futures_util::FutureExt;
use openmind_adapters::client;
use openmind_adapters::linked::AllApps;
use openmind_adapters::old_systems::AllOldSystems;
use openmind_adapters::stripe::StripeAccounts;
use openmind_contract::card_accounts::{
    CardAccount, CardAccounts, ConnectCardAccount, DisconnectCardAccount,
};
use openmind_contract::sign_in::Token;
use openmind_core::agent::Program;
use openmind_core::card_account::{AccountState, MoneyKind};
use openmind_ports::ambient::Clock;
use openmind_ports::http::{Http, Pause, Url};
use openmind_ports::messages::MessageSender;
use openmind_ports::outside_sign_in::{CodeExchange, OutsideSignIn};
use openmind_ports::programs::Programs;
use openmind_ports::service::ServiceFault;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::google::FakeGoogle;
use openmind_testkit::http::{Reports, SameByte};
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::stripe::{FakeStripe, Mishap};
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

mod at_reader;
mod back_there;
mod balance;
mod balance_odd;
pub mod boxed;
mod boxed_bills;
mod boxed_robots;
mod boxed_saved;
pub mod buying;
mod codes;
mod courses;
mod credit;
mod disputes;
mod failing;
mod fees;
mod gifts;
mod giving_back;
mod keeping;
pub mod outages;
mod restored;
mod saved;
mod unused;
mod year;

use super::office::{ANA, BO, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::before::{Services, before};
use crate::card_accounts::ListCardAccounts;
use crate::effects::{Outside, run_due};

pub fn world(http: Rc<dyn Http>, clock: &Rc<SetClock>) -> client::Outside {
    client::Outside {
        http,
        clock: Rc::<SetClock>::clone(clock),
        pause: Rc::<SetClock>::clone(clock),
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    }
}

pub fn through(http: Rc<dyn Http>, clock: &Rc<SetClock>) -> StripeAccounts {
    StripeAccounts::new(world(http, clock))
}

pub fn apps_through(http: Rc<dyn Http>, clock: &Rc<SetClock>) -> AllApps {
    AllApps::new(&world(http, clock))
}

/// For what has nothing to do with cards.
pub fn no_cards() -> StripeAccounts {
    let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
    through(Rc::new(FakeStripe::new(Rc::clone(&clock), [])), &clock)
}

/// For what has nothing to do with moving here.
pub fn no_old_systems() -> AllOldSystems {
    let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
    let http = Rc::new(FakeGoogle::new(Rc::clone(&clock), []));
    AllOldSystems::new(&world(http, &clock))
}

/// For what has nothing to do with connected apps.
pub fn no_apps() -> AllApps {
    let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
    apps_through(Rc::new(FakeGoogle::new(Rc::clone(&clock), [])), &clock)
}

pub struct Nobody;

#[async_trait(?Send)]
impl OutsideSignIn for Nobody {
    async fn exchange(&self, _: &CodeExchange) -> Result<Secret, ServiceFault> {
        unreachable!("nobody signs in here")
    }
}

#[async_trait(?Send)]
impl Programs for Nobody {
    async fn describe(&self, _: Url) -> Result<Program, ServiceFault> {
        unreachable!("no program comes here")
    }
}

/// An office with a Stripe around the corner.
pub struct Till {
    pub office: Office,
    pub clock: Rc<SetClock>,
    pub stripe: Rc<FakeStripe>,
    pub mail: Mailbox,
    pub robots: boxed_robots::Widget,
    accounts: StripeAccounts,
}

const KEYS: (&str, &str) = ("rk_live_51Example", "pk_live_51Example");

impl Till {
    pub fn open(mishaps: &[Mishap]) -> Self {
        let office = Office::open();
        let clock = Rc::new(SetClock::at(office.now));
        let stripe = FakeStripe::new(Rc::clone(&clock), mishaps.iter().copied());
        let stripe = Rc::new(stripe);
        Self {
            accounts: through(Rc::<FakeStripe>::clone(&stripe), &clock),
            office,
            clock,
            stripe,
            mail: Mailbox::default(),
            robots: boxed_robots::Widget::default(),
        }
    }

    /// As the web does it: what another service must say is asked first.
    fn first(
        &self,
        person: u8,
        (path, input): (&str, &str),
        then: impl FnOnce(&Ask<'_>) -> Outcome,
    ) -> Outcome {
        let actor = self.office.person(person);
        let ask = Ask {
            now: self.clock.now(),
            ..self.office.studio.ask(&actor)
        };
        self.first_as(&ask, (path, input), then)
    }

    fn first_as(
        &self,
        ask: &Ask<'_>,
        (path, input): (&str, &str),
        then: impl FnOnce(&Ask<'_>) -> Outcome,
    ) -> Outcome {
        let services = Services {
            sign_in: &Nobody,
            programs: &Nobody,
            accounts: &self.accounts,
            old_systems: &no_old_systems(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            robots: &self.robots,
        };
        let store = &self.office.studio.store;
        let said = before(services, store, ask, (path, input));
        let said = said.now_or_never().unwrap()?;
        let ask = Ask {
            outside: said.as_ref(),
            ..*ask
        };
        then(&ask)
    }

    pub fn act<C: Command>(&self, person: u8, command: &C) -> Outcome {
        let input = serde_json::to_string(command).unwrap();
        let key = self.office.studio.ids.next("press-of-a-button");
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&key),
        };
        self.first(person, (C::FACTS.path, &input), |ask| {
            execute::<C>(&self.office.studio.store, ask, sent)
        })
    }

    pub fn asks<Q: Query>(&self, person: u8, input: &str) -> Outcome {
        let sent = Sent {
            input: Input::Pairs(input),
            idempotency_key: None,
        };
        self.first(person, (Q::FACTS.path, input), |ask| {
            answer::<Q>(&self.office.studio.store, ask, sent)
        })
    }

    /// Does what is due now.
    pub fn works(&self) {
        self.works_with(&*self.clock, &self.mail);
    }

    fn works_with(&self, pause: &dyn Pause, messages: &dyn MessageSender) {
        let outside = Outside {
            store: &self.office.studio.store,
            clock: &*self.clock,
            pause,
            secrets: &self.office.studio.secrets,
            ids: &self.office.studio.ids,
            messages,
            files: &MemoryFiles::default(),
            accounts: &self.accounts,
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            entropy: &self.office.studio.bytes,
            websites: &SomeWebsites::default(),
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        run_due(outside).now_or_never().unwrap().unwrap();
    }

    /// With an account that takes cards.
    pub fn connected() -> Self {
        let till = Self::open(&[]);
        till.connects(ANA, KEYS).unwrap();
        till.works();
        till
    }

    fn connects(&self, person: u8, (secret, public): (&str, &str)) -> Outcome {
        let wanted = ConnectCardAccount {
            merchant_id: id(1),
            secret_key: Token(Secret::new(secret.to_owned())),
            public_key: public.to_owned(),
        };
        self.act(person, &wanted)
    }

    fn account(&self) -> Option<CardAccount> {
        let accounts: CardAccounts = read(self.office.look::<ListCardAccounts>(ANA));
        accounts.items.into_iter().next().unwrap().account
    }
}

fn refused(outcome: Outcome) -> ProblemCode {
    outcome.unwrap_err().problem.code
}

#[test]
fn a_key_is_tried_kept_and_never_shown() {
    let till = Till::open(&[]);
    assert_eq!(till.account(), None);
    let answer = body(till.connects(ANA, KEYS)).unwrap();
    assert!(!answer.contains("51Example"), "{answer}");
    let account = till.account().unwrap();
    assert_eq!(account.state, AccountState::Connecting);
    assert_eq!(account.money, MoneyKind::Real);
    till.works();
    let origin = "https://studio.example";
    let hook = format!("{origin}/hooks/{}", account.connection_id);
    assert_eq!(till.stripe.webhooks(), [hook]);
    assert_eq!(till.account().unwrap().state, AccountState::Working);
    let open = "SELECT count(*) AS n FROM connections WHERE credentials_sealed LIKE '%51Ex%'";
    assert_eq!(till.office.studio.count(open), 0);
}

#[test]
fn keys_that_do_not_fit_or_do_not_open_are_wrong_fields() {
    let till = Till::open(&[]);
    for (keys, field) in [
        (("sk_live_51Example", KEYS.1), "secret_key"),
        ((KEYS.0, "pk_test_51Example"), "public_key"),
    ] {
        assert_eq!(wrong(till.connects(ANA, keys))[0].0, field);
    }
    till.stripe.closes("refunds");
    assert_eq!(wrong(till.connects(ANA, KEYS))[0].0, "secret_key");
    assert_eq!(till.account(), None);
}

#[test]
fn when_stripe_is_down_nothing_is_kept() {
    let till = Till::open(&[Mishap::Fail; 9]);
    let outcome = till.connects(ANA, KEYS);
    assert_eq!(refused(outcome), ProblemCode::ServiceUnavailable);
    assert_eq!(till.account(), None);
}

#[test]
fn who_may_not_connect_an_account_does_not_make_us_ask_stripe() {
    // Stripe would only fail, so this answer came without asking it.
    let till = Till::open(&[Mishap::Fail; 9]);
    assert_eq!(refused(till.connects(BO, KEYS)), ProblemCode::NotAllowed);
}

#[test]
fn a_new_key_of_the_same_account_keeps_the_news_coming() {
    let till = Till::open(&[]);
    till.connects(ANA, KEYS).unwrap();
    till.works();
    let before = till.account();
    till.connects(ANA, ("rk_live_52Another", KEYS.1)).unwrap();
    till.works();
    assert_eq!(till.account(), before);
    assert_eq!(till.stripe.webhooks().len(), 1);
    // Another account has to wait until this one is gone.
    let other = ("rk_live_53Another", "pk_live_53Another");
    assert_eq!(
        refused(till.connects(ANA, other)),
        ProblemCode::AlreadyThere
    );
    let gone = DisconnectCardAccount {
        connection_id: before.unwrap().connection_id,
        even_if_open: false,
    };
    assert!(till.act(ANA, &gone).is_ok());
    assert_eq!(till.account(), None);
    assert_eq!(refused(till.act(ANA, &gone)), ProblemCode::NotFound);
    assert!(till.connects(ANA, other).is_ok());
    let kept = "SELECT count(*) AS n FROM connections WHERE credentials_sealed IS NOT NULL";
    assert_eq!(till.office.studio.count(kept), 1);
}

#[test]
fn keys_saved_twice_ask_for_the_news_once() {
    let till = Till::open(&[]);
    till.connects(ANA, KEYS).unwrap();
    till.connects(ANA, KEYS).unwrap();
    till.works();
    assert_eq!(till.stripe.webhooks().len(), 1);
    assert_eq!(till.account().unwrap().state, AccountState::Working);
}

#[test]
fn an_account_that_is_gone_is_not_set_up() {
    let till = Till::open(&[]);
    till.connects(ANA, KEYS).unwrap();
    let connection_id = till.account().unwrap().connection_id;
    let gone = DisconnectCardAccount {
        connection_id,
        even_if_open: false,
    };
    till.act(ANA, &gone).unwrap();
    till.works();
    assert_eq!(till.stripe.webhooks().len(), 0);
    let dropped = "SELECT count(*) AS n FROM effects WHERE state = 'dropped'";
    assert_eq!(till.office.studio.count(dropped), 1);
}

#[test]
fn a_move_asks_for_news_again_only_when_it_says_so() {
    let till = Till::connected();
    let id = till.account().unwrap().connection_id;
    let files = MemoryFiles::default();
    let apps = no_apps();
    let texting = Phones::default();
    let websites = SomeWebsites::default();
    let (videos, rooms) = (VideoShelf::default(), LiveHouse::default());
    let outside = Outside {
        store: &till.office.studio.store,
        clock: &*till.clock,
        pause: &*till.clock,
        secrets: &till.office.studio.secrets,
        ids: &till.office.studio.ids,
        messages: &till.mail,
        files: &files,
        accounts: &till.accounts,
        apps: &apps,
        texting: &texting,
        videos: &videos,
        rooms: &rooms,
        entropy: &till.office.studio.bytes,
        websites: &websites,
        old_sides: &openmind_ports::moving::NoOldInstances,
        copy: None,
    };
    let address = format!("https://new.example.com/hooks/{id}");
    let quiet = crate::card_accounts::set_up(outside, (&id, &address), "one", false)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert!(quiet.is_none());
    assert_eq!(till.stripe.webhooks().len(), 1);
    let asked = crate::card_accounts::set_up(outside, (&id, &address), "two", true)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert!(asked.is_some());
    assert_eq!(till.stripe.webhooks().len(), 2);
}
