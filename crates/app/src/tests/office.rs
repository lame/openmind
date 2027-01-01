//! A studio with people, where commands run as one of them, with the roles that person has now.

use std::cell::Cell;

use futures_util::FutureExt;
use openmind_contract::me::Me;
use openmind_contract::problem::Problem;
use openmind_contract::sites::SiteAllows;
use openmind_contract::team::{GiveRole, RoleChoice};
use openmind_contract::telling::SetMyReminders;
use openmind_core::access::OwnWork;
use openmind_ports::repos::Store;
use openmind_ports::repos::sites::SiteRow;

use super::apart::Asking;
use super::second_factor::read;
use super::*;
use crate::action::Page;
use crate::jobs::run_at_once;
use crate::me::GetMe;
use crate::pieces::{AT_ONCE, Pieces};

/// A studio with Ana, its owner, and with Bo and Cy, who hold no role yet.
pub struct Office {
    pub studio: Studio,
    pub now: Timestamp,
    presses: Cell<u32>,
}

pub const ANA: u8 = 1;
pub const BO: u8 = 2;
pub const CY: u8 = 3;

impl Office {
    pub fn open() -> Self {
        let studio = Studio::set_up();
        studio.script(
            "INSERT INTO studios VALUES
               ('stu_00000000010000000000000000', 'both', 'mer_00000000010000000000000000', 'x', 'X', 'America/New_York',
                'en', '{}', 'open', 0, 1);
             INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('per_00000000020000000000000000', 'Bo', 'Eng', 'active', 0, 0),
               ('per_00000000030000000000000000', 'Cy', 'Fox', 'active', 0, 0),
               ('per_00000000040000000000000000', 'Di', 'Gil', 'archived', 0, 0);
             INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
             VALUES ('rol_00000000010000000000000000', 'per_00000000010000000000000000', 'owner', 0);",
        );
        Self {
            studio,
            now: "2027-01-05T14:00:00Z".parse().unwrap(),
            presses: Cell::default(),
        }
    }

    pub fn person(&self, number: u8) -> Actor {
        let mut roles = Vec::new();
        let store = &self.studio.store;
        let found = store.look(&mut |repos| {
            roles = repos.people().roles(&id(number))?;
            Ok(())
        });
        found.unwrap();
        Actor::Person {
            id: id(number),
            roles,
            held_back: Vec::new(),
            strength: Strength::Strong,
        }
    }

    pub fn act<C: Command>(&self, person: u8, command: &C) -> Outcome {
        self.act_between(person, command, |_| {})
    }

    /// The same, and what others do after each of its rounds. They are as small as they can be.
    pub fn act_between<C: Command>(
        &self,
        person: u8,
        command: &C,
        mut others: impl FnMut(usize),
    ) -> Outcome {
        self.presses.set(self.presses.get().saturating_add(1));
        let key = format!("press-number-{:05}", self.presses.get());
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(command).unwrap()),
            idempotency_key: Some(&key),
        };
        let actor = self.person(person);
        let pieces = Pieces::of(1);
        let ask = Ask {
            now: self.now,
            pieces: Some(&pieces),
            ..self.studio.ask(&actor)
        };
        for round in 1_usize.. {
            let outcome = execute::<C>(&self.studio.store, &ask, sent);
            if !pieces.go_on() {
                return outcome;
            }
            assert!(C::SEARCHES_FIRST, "{} is in pieces", C::FACTS.name);
            others(round);
        }
        unreachable!("it comes to an end")
    }

    /// Puts the website of `on_website` in the studio's list, which an order from there needs.
    pub fn lists_the_website(&self) {
        self.studio.script(
            r#"INSERT INTO sites VALUES ('sit_00000000010000000000000000', NULL, 'Our website',
                 '["https://www.example.com"]', '[]', '{"sign_in":true,"payment":true}', 0, NULL, 1);"#,
        );
    }

    /// The same person, signed in on the studio's website.
    pub fn act_on_site<C: Command>(&self, person: u8, command: &C) -> Outcome {
        self.presses.set(self.presses.get().saturating_add(1));
        let key = format!("press-number-{:05}", self.presses.get());
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(command).unwrap()),
            idempotency_key: Some(&key),
        };
        let (actor, page) = on_website(person);
        let ask = Ask {
            now: self.now,
            page: Some(&page),
            ..self.studio.ask(&actor)
        };
        execute::<C>(&self.studio.store, &ask, sent)
    }

    /// Reads as someone who is signed in on a website of the studio.
    pub fn ask_on_site<Q: Query>(&self, person: u8) -> Outcome {
        let (actor, page) = on_website(person);
        let ask = Ask {
            now: self.now,
            page: Some(&page),
            ..self.studio.ask(&actor)
        };
        answer::<Q>(&self.studio.store, &ask, NOTHING)
    }

    /// Reads as the website's own server, with its key and nobody signed in.
    pub fn ask_as_server<Q: Query>(&self, sent: Sent<'_>) -> Outcome {
        let (_, page) = on_website(CY);
        let page = Page {
            is_server: true,
            ..page
        };
        let ask = Ask {
            now: self.now,
            page: Some(&page),
            ..self.studio.ask(&Actor::Visitor)
        };
        answer::<Q>(&self.studio.store, &ask, sent)
    }

    /// Our own timed work, as it is due now.
    pub fn run_jobs(&self) {
        let actor = Actor::Job(OwnWork::TimedJobs);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        run_at_once(&self.studio.store, &ask).unwrap();
    }

    pub fn look<Q: Query>(&self, person: u8) -> Outcome {
        self.ask::<Q>(person, NOTHING)
    }

    /// The same, with an input as it stands in an address.
    pub fn ask<Q: Query>(&self, person: u8, sent: Sent<'_>) -> Outcome {
        let actor = self.person(person);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        let outcome = answer::<Q>(&self.studio.store, &ask, sent);
        // Whatever a test asks of the reports, the copy has to say the same.
        if Q::FACTS.path.starts_with("/api/v1/reports/") {
            let asking = Asking::at(&self.studio, self.now);
            asking.fill();
            let asked = self.studio.beside.asked.get();
            let told = self.ask_beside::<Q>(person, sent, &asking);
            // Each refusal has a reference of its own.
            let said = |outcome: &Outcome| match outcome {
                Ok(answer) => Ok(answer.clone()),
                Err(failed) => Err((failed.problem.code, failed.problem.fields.clone())),
            };
            assert_eq!(said(&told), said(&outcome), "the copy for reports");
            let was_asked = self.studio.beside.asked.get() > asked;
            assert_eq!(was_asked, outcome.is_ok(), "{}", Q::FACTS.name);
        }
        outcome
    }

    /// The same where there is a copy for reports.
    pub fn ask_beside<Q: Query>(&self, person: u8, sent: Sent<'_>, asking: &Asking<'_>) -> Outcome {
        let actor = self.person(person);
        let pieces = Pieces::beside_a_copy(AT_ONCE);
        let ask = Ask {
            now: self.now,
            pieces: Some(&pieces),
            ..self.studio.ask(&actor)
        };
        loop {
            let outcome = answer::<Q>(&self.studio.store, &ask, sent);
            if !pieces.go_on() {
                return outcome;
            }
            pieces.ask_copy(Some(asking)).now_or_never().unwrap();
        }
    }

    /// The same in pieces of this size, and in how many rounds it was read.
    pub fn ask_in_pieces<Q: Query>(
        &self,
        person: u8,
        sent: Sent<'_>,
        at_once: u32,
    ) -> (Outcome, usize) {
        let actor = self.person(person);
        let pieces = Pieces::of(at_once);
        let ask = Ask {
            now: self.now,
            pieces: Some(&pieces),
            ..self.studio.ask(&actor)
        };
        let mut rounds = 1;
        loop {
            let outcome = answer::<Q>(&self.studio.store, &ask, sent);
            if !pieces.go_on() {
                return (outcome, rounds);
            }
            rounds = rounds.saturating_add(1);
        }
    }

    pub fn me(&self, person: u8) -> Me {
        read(self.look::<GetMe>(person))
    }

    pub fn give(&self, by: u8, to: u8, role: Role, studio: Option<u8>) -> Outcome {
        self.gives(by, give(to, RoleChoice::Named { role }, studio))
    }

    /// The same, with the email they have already, or with one of our own making. It is left out for
    /// who works here. Few tests are about that email, so ours is gone afterwards, and so is the
    /// letter about the role.
    pub fn gives(&self, by: u8, role: GiveRole) -> Outcome {
        let mut email = None;
        let found = self.studio.store.look(&mut |repos| {
            let is_owners = role.role == RoleChoice::Named { role: Role::Owner };
            if is_owners || repos.people().roles(&role.person_id)?.is_empty() {
                let known = repos.people().mailbox(&role.person_id)?;
                email = Some(known.map_or_else(
                    || format!("{}@example.com", role.person_id),
                    |known| known.email.as_str().to_owned(),
                ));
            }
            Ok(())
        });
        found.unwrap();
        let given = self.act(
            by,
            &GiveRole {
                email: email.map(Into::into),
                ..role
            },
        );
        self.studio.script(
            "DELETE FROM contact_points WHERE value = person_id || '@example.com';
             DELETE FROM effects WHERE effect_json LIKE '%works_here%';",
        );
        given
    }
}

/// A website where everything is turned on, and this person there.
pub fn on_website(person: u8) -> (Actor, Page) {
    let origin = "https://www.example.com";
    let site = SiteRow {
        id: id(1),
        studio: None,
        name: "Our website".to_owned(),
        origins: vec![origin.parse().unwrap()],
        returns: vec![],
        allows: SiteAllows {
            sign_in: true,
            payment: true,
        },
        version: 1,
    };
    let actor = Actor::OnSite {
        person: id(person),
        site: site.id.clone(),
        session: id(1),
    };
    let page = Page {
        origin: origin.to_owned(),
        site: Some(site),
        is_server: false,
        cookie: None,
    };
    (actor, page)
}

pub fn give(to: u8, role: RoleChoice, studio: Option<u8>) -> GiveRole {
    GiveRole {
        person_id: id(to),
        role,
        studio_id: studio.map(id),
        email: None,
    }
}

/// The fields that were refused.
pub fn wrong(outcome: Outcome) -> Vec<(String, FieldCode)> {
    let Problem { fields, .. } = outcome.unwrap_err().problem;
    fields.into_iter().map(|it| (it.field, it.code)).collect()
}

/// The links in emails lead to where those who run the studio work, also after the domain changed.
#[test]
fn the_address_follows_whoever_runs_the_studio() {
    let office = Office::open();
    let address = || {
        let mut found = None;
        let looked = office.studio.store.look(&mut |repos| {
            found = repos.company().address()?;
            Ok(())
        });
        looked.unwrap();
        found
    };
    let acts_at = |person: u8, origin: &str| {
        let actor = office.person(person);
        let ask = Ask {
            origin,
            ..office.studio.ask(&actor)
        };
        let input = serde_json::to_string(&SetMyReminders::example()).unwrap();
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&format!("press-at-{person}-{origin}")),
        };
        assert!(execute::<SetMyReminders>(&office.studio.store, &ask, sent).is_ok());
    };
    acts_at(CY, "https://elsewhere.example");
    assert_eq!(address(), None, "the front desk does not run it");
    acts_at(ANA, "https://first.example");
    assert_eq!(address().as_deref(), Some("https://first.example"));
    acts_at(ANA, "https://second.example");
    acts_at(CY, "https://first.example");
    assert_eq!(address().as_deref(), Some("https://second.example"));
}
