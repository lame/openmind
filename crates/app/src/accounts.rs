//! How people sign in, as staff see it, and what staff can do when someone has lost their phone or
//! must not come in any more. Nobody signs in for someone else here, or sees a password.

use openmind_contract::accounts::{
    Account, AccountBlock, AccountLine, Accounts, AccountsShown, AllowSignIn, BlockSignIn,
    GetAccount, ListAccounts, ResetSecondFactor, SignOutPerson,
};
use openmind_contract::me::{Done, Sessions};
use openmind_contract::people::ContactAddress;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Need, Permission};
use openmind_core::id::{ContactPoint, Id, Person};
use openmind_ports::decide::About;
use openmind_ports::effects::Notice;
use openmind_ports::repos::accounts::AccountRow;
use openmind_ports::repos::directory::{ContactRow, Reach};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::agents::stop_all;
use crate::form::Form;
use crate::letting_in::end_ways_in;
use crate::me::sessions;
use crate::people::{address, check_reach, known, reached};
use crate::sign_in::second_step::ways;
use crate::sign_in::{end_all, recovery, tell_at};

const USUAL_PAGE: u32 = 50;
const LONGEST_PAGE: u32 = 200;
const LONGEST_REASON: usize = 300;

fn edits() -> Need {
    Need::CanSomewhere(Permission::PeopleEdit)
}

/// The person, if who asks may change how they sign in.
fn changeable(id: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Id<Person>, Stop> {
    let person = known(id, repos)?.id;
    check_reach(&person, repos, ask)?;
    Ok(person)
}

fn line(row: AccountRow) -> AccountLine {
    AccountLine {
        person_id: row.person,
        given_name: row.name.given,
        family_name: row.name.family,
        email: row.email.map(|email| email.as_str().to_owned()),
        works_here: row.works_here,
        last_seen_at: row.last_seen_at,
        signed_in: row.is_in,
        blocked: row.is_blocked,
    }
}

impl Query for ListAccounts {
    type Answer = Accounts;
    const FACTS: Facts = Facts {
        name: "list_accounts",
        path: "/api/v1/accounts",
        title: "Who signs in",
        description: "The people who sign in, here or on the studio's websites: whoever came last first, or those whom staff keep out. Colleagues are only shown to who may change how they sign in. Also how many there are, with everyone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        edits()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Accounts, Stop> {
        let most = self.limit.unwrap_or(USUAL_PAGE);
        if !(1..=LONGEST_PAGE).contains(&most) {
            return Err(Refusal::fields(&[("limit", FieldCode::WrongForm)]).into());
        }
        let rows = match self.show {
            AccountsShown::Recent => repos.accounts().recent(most, ask.now)?,
            AccountsShown::Blocked => repos.accounts().blocked(most, ask.now)?,
        };
        let mut items = Vec::new();
        for row in rows {
            if !row.works_here || may_change(&row.person, repos, ask)? {
                items.push(line(row));
            }
        }
        let counts = repos.accounts().count_accounts(ask.now)?;
        Ok(Accounts {
            items,
            accounts: counts.accounts,
            signed_in: counts.signed_in,
            blocked: counts.blocked,
        })
    }
}

impl Query for GetAccount {
    type Answer = Account;
    const FACTS: Facts = Facts {
        name: "get_account",
        path: "/api/v1/accounts/one",
        title: "How someone signs in",
        description: "The addresses, second factors and other services with which one person signs in, where they are signed in now, and whether staff keep them out. Of a colleague, that is only said to who may change it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        edits()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Account, Stop> {
        let person = known(&repos.joining().now_of(&self.person_id)?, repos)?.id;
        if !may_change(&person, repos, ask)? {
            return Ok(untold(person));
        }
        let contacts = repos.directory().contacts(&person)?.into_iter();
        let proven = contacts.filter(|row| row.signs_in);
        let emails = proven.filter_map(|row| match address(row.reach) {
            ContactAddress::Email { email } => Some(email),
            ContactAddress::Phone { .. } => None,
        });
        let block = repos.accounts().block(&person)?;
        Ok(Account {
            emails: emails.collect(),
            has_password: repos.factors().password(&person)?.is_some(),
            second_ways: ways(repos, &person)?,
            services: repos.accounts().services_of(&person)?,
            sessions: sessions(&person, repos, ask)?,
            last_seen_at: repos.accounts().last_seen(&person)?,
            blocked: block.map(|block| AccountBlock {
                reason: block.reason,
                by: format!("{} {}", block.by.given, block.by.family)
                    .trim()
                    .to_owned(),
                at: block.at,
            }),
            may_change: true,
            person_id: person,
        })
    }
}

/// How a colleague signs in would help whoever wants to come in as them.
fn untold(person_id: Id<Person>) -> Account {
    Account {
        person_id,
        emails: Vec::new(),
        has_password: false,
        second_ways: Vec::new(),
        services: Vec::new(),
        sessions: Sessions {
            items: Vec::new(),
            sites: Vec::new(),
        },
        last_seen_at: None,
        blocked: None,
        may_change: false,
    }
}

/// Someone who only has to show their second factor again may, because that is asked for then.
fn may_change(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    match changeable(person, repos, ask) {
        Ok(_) => Ok(true),
        Err(Stop::Refused(refusal)) => Ok(refusal.code == ProblemCode::NeedsStrongSignIn),
        Err(stop) => Err(stop),
    }
}

impl Command for SignOutPerson {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "sign_out_person",
        path: "/api/v1/accounts/sign-out",
        title: "Sign someone out everywhere",
        description: "Ends every sign-in of someone, here and on the studio's websites, and stops the programs that act for them. They can sign in again. For someone who works here, only who gives roles can do it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(edits()))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        reached(&self.person_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = changeable(&self.person_id, repos, ask)?;
        end_all(&person, repos, ask)?;
        stop_all(Some(&person), repos, ask)?;
        Ok(Done {})
    }
}

impl Command for BlockSignIn {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "block_sign_in",
        path: "/api/v1/accounts/block",
        title: "Keep someone out",
        description: "Signs someone out everywhere, stops the programs that act for them, and refuses every later sign-in, here and on the studio's websites, until a colleague lets them in again. What they have booked stays. For someone who works here, only who gives roles can do it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(2),
            reason: "Someone else reads their email.".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(edits()))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        reached(&self.person_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let reason = form.text("reason", &self.reason, LONGEST_REASON);
        form.finish()?;
        let person = changeable(&self.person_id, repos, ask)?;
        let by = ask.person()?;
        if *by == person {
            // Nobody could let them in again, if they are the only owner.
            return Err(ProblemCode::NotAllowed.into());
        }
        repos
            .accounts()
            .set_block(&person, (&reason, by), ask.now)?;
        repos.agents().end_grants(Some(&person), ask.now)?;
        end_all(&person, repos, ask)?;
        // That ends the connection to a calendar of their own.
        repos.jobs().hurry(JobName::CompareApps, ask.now)?;
        let event = DomainEvent::SignInBlocked { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for AllowSignIn {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "allow_sign_in",
        path: "/api/v1/accounts/allow",
        title: "Let someone in again",
        description: "Someone whom staff kept out can sign in again, in the same ways as before.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(edits()))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        reached(&self.person_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = changeable(&self.person_id, repos, ask)?;
        if repos.accounts().lift_block(&person)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        let event = DomainEvent::SignInAllowed { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

/// The main email, or another that signs them in if that one does not.
fn kept_email(contacts: &[ContactRow]) -> Option<&Id<ContactPoint>> {
    let emails = contacts
        .iter()
        .filter(|row| row.signs_in && matches!(row.reach, Reach::Email(_)));
    let kept = emails.max_by_key(|row| (row.is_main, row.is_proven));
    kept.map(|row| &row.id)
}

impl Command for ResetSecondFactor {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "reset_second_factor",
        path: "/api/v1/accounts/reset-second-factor",
        title: "Take away someone's second factors",
        description: "For someone who lost their phone and their recovery codes: removes their passkeys, their authenticator app and the codes, signs them out everywhere, stops the programs that act for them, and tells them by email. Until they add one again, their password or a code by email is enough to get in, so be sure that it is them who asks. For someone who works here, only who gives roles can do it. It also takes away their password, their other addresses and the other services that sign them in, so only a code to their main email is left, and what their role allows stands still until they add a second factor.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        reached(&self.person_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = changeable(&self.person_id, repos, ask)?;
        if *ask.person()? == person {
            // Their own page asks for the factor itself first.
            return Err(ProblemCode::NotAllowed.into());
        }
        if !recovery::has_any(&person, repos)? {
            return Err(ProblemCode::NotFound.into());
        }
        let contacts = repos.directory().contacts(&person)?;
        stop_all(Some(&person), repos, ask)?;
        if repos.people().roles(&person)?.is_empty() {
            recovery::take_all(&person, repos)?;
            end_all(&person, repos, ask)?;
        } else {
            // With one factor someone could add the first new one, so only the mailbox that the
            // studio writes to is left.
            end_ways_in(&person, kept_email(&contacts), repos, ask)?;
        }
        let notice = Notice::SecondFactorReset;
        let event = DomainEvent::SignInWaysChanged {
            person: person.clone(),
            notice: notice.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        // Each of them opens the account by a code now, and staff may have written one down since.
        for contact in &contacts {
            if let Reach::Email(address) = &contact.reach {
                tell_at(address, (&person, notice.clone()), repos, ask)?;
            }
        }
        Ok(Done {})
    }
}
