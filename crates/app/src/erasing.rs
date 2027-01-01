//! A studio erases a client, or a client erases themselves. It cannot be undone.

use std::collections::BTreeSet;
use std::str::FromStr;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::erasing::{
    EraseMe, ErasePerson, ErasureInfo, ErasureLook, Erasures, ListErasures, LookAtErasure,
    LookAtMyErasure, Mention, MyErasureLook,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::card_account::AccountState;
use openmind_core::erasing::is_named;
use openmind_core::id::{Connection, Id, Merchant, Person, StoredFile};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::linked::LinkState;
use openmind_core::sign_in::after;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::linked::OurAudience;
use openmind_ports::payments::ProviderCustomer;
use openmind_ports::repos::directory::{DirectoryRow, Reach};
use openmind_ports::repos::erasing::{Erasure, ErrandRow, ErrandService, Imported};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{DomainEvent, Ending, Repos};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, SessionChange, Stop};
use crate::effects::Outside;
use crate::linked::catch_up::Trouble;
use crate::linked::keys::{self, Key};
use crate::people::known;
use crate::pieces::piece;
use crate::sign_in::Standing;
use crate::words;

pub(crate) mod notes;
mod search;

const MOST: u32 = 100;
const ERRANDS_AT_ONCE: u32 = 10;
const ERASE_OUTSIDE_FOR: SignedDuration = SignedDuration::from_hours(24);
const STRIPE_REMOVE: &str = "stripe.remove_customer";
const MAILCHIMP_ERASE: &str = "mailchimp.erase_member";
const TWILIO_REMOVE: &str = "twilio.remove_message";

fn may_look() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

fn may_erase() -> Need {
    Need::Strong(Box::new(may_look()))
}

/// A keyed hash of what another system may bring again: their number there, at their merchant.
pub fn client_mark(
    root: &RootKey,
    merchant: &Id<Merchant>,
    source: &str,
    outside_id: &str,
) -> String {
    root.mark_text(
        Purpose::Erased,
        &format!("client\n{merchant}\n{source}\n{outside_id}"),
    )
}

/// A keyed hash of an address that another system may bring again.
pub fn email_mark(root: &RootKey, address: &str) -> String {
    root.mark_text(
        Purpose::Erased,
        &format!("email\n{}", address.to_lowercase()),
    )
}

/// A keyed hash of an address and the given name it stood with. None without a given name.
pub fn address_mark(root: &RootKey, address: &str, given_name: &str) -> Option<String> {
    let given = given_name.trim().to_lowercase();
    if given.is_empty() {
        return None;
    }
    Some(root.mark_text(Purpose::Erased, &format!("address\n{address}\n{given}")))
}

fn read<T: FromStr>(text: &str, column: &'static str) -> Result<T, DbFault> {
    text.parse().map_err(|_| DbFault::Corrupt { column })
}

/// What an account that is gone or cannot be used now says about an errand.
enum Hold {
    Go,
    Gone,
    Wait(FaultKind),
}

fn account_hold(state: AccountState) -> Hold {
    match state {
        AccountState::Working | AccountState::Connecting => Hold::Go,
        AccountState::NeedsSignIn => Hold::Wait(FaultKind::SignIn),
        AccountState::Paused => Hold::Wait(FaultKind::Refused),
        AccountState::Removed => Hold::Gone,
    }
}

fn link_hold(state: LinkState) -> Hold {
    match state {
        LinkState::Working => Hold::Go,
        LinkState::NeedsSignIn => Hold::Wait(FaultKind::SignIn),
        LinkState::Paused => Hold::Wait(FaultKind::Refused),
        LinkState::Removed => Hold::Gone,
    }
}

fn not_yet(service: Service, step: &'static str, kind: FaultKind) -> Written<()> {
    Written::Not(ServiceFault {
        service,
        step: Step(step),
        kind,
        status: None,
        code: None,
        retry_after: None,
    })
}

fn judge(written: Option<Written<()>>) -> Result<(), Written<()>> {
    match written {
        None | Some(Written::Done(())) => Ok(()),
        Some(Written::Maybe(fault) | Written::Not(fault)) if fault.kind == FaultKind::NotFound => {
            Ok(())
        }
        Some(Written::Maybe(fault)) => Err(Written::Maybe(fault)),
        Some(Written::Not(fault)) => Err(Written::Not(fault)),
    }
}

/// What became of one errand.
enum Attempt {
    Done,
    Failed {
        fault: Written<()>,
        /// Whether the account is held, not the request.
        is_held: bool,
    },
}

fn failed(fault: Written<()>) -> Attempt {
    Attempt::Failed {
        fault,
        is_held: false,
    }
}

fn held(service: Service, step: &'static str, kind: FaultKind) -> Attempt {
    Attempt::Failed {
        fault: not_yet(service, step, kind),
        is_held: true,
    }
}

fn judged(written: Option<Written<()>>) -> Attempt {
    match judge(written) {
        Ok(()) => Attempt::Done,
        Err(fault) => failed(fault),
    }
}

async fn erase_at_stripe(outside: Outside<'_>, errand: &ErrandRow) -> Result<Attempt, DbFault> {
    let merchant: Id<Merchant> = read(&errand.place, "place")?;
    let mut account = None;
    outside.store.look(&mut |repos| {
        account = crate::card_accounts::account_of(&merchant, repos)?;
        Ok(())
    })?;
    let Some(account) = account else {
        return Ok(Attempt::Done);
    };
    match account_hold(account.state) {
        Hold::Go => {}
        Hold::Gone => return Ok(Attempt::Done),
        Hold::Wait(kind) => return Ok(held(Service::Stripe, STRIPE_REMOVE, kind)),
    }
    let root = &outside.secrets.root;
    let Some(client) = crate::card_accounts::open(&account, root, outside.accounts)? else {
        return Ok(Attempt::Done);
    };
    let customer: ProviderCustomer = read(&errand.reference, "reference")?;
    Ok(judged(Some(client.remove_customer(&customer).await)))
}

async fn erase_at_twilio(outside: Outside<'_>, errand: &ErrandRow) -> Result<Attempt, DbFault> {
    let merchant: Id<Merchant> = read(&errand.place, "place")?;
    let mut row = None;
    outside.store.look(&mut |repos| {
        row = crate::texts::accounts::account_of(&merchant, repos)?;
        Ok(())
    })?;
    let Some(row) = row else {
        return Ok(Attempt::Done);
    };
    match account_hold(row.state) {
        Hold::Go => {}
        Hold::Gone => return Ok(Attempt::Done),
        Hold::Wait(kind) => return Ok(held(Service::Twilio, TWILIO_REMOVE, kind)),
    }
    let root = &outside.secrets.root;
    let Some(account) = crate::texts::accounts::open(&row, root, outside.texting)? else {
        return Ok(Attempt::Done);
    };
    Ok(judged(Some(account.remove(&errand.reference).await)))
}

async fn mailchimp_access(
    outside: Outside<'_>,
    link: &mut openmind_ports::repos::linked::LinkRow,
) -> Result<Result<openmind_core::secret::Secret, Written<()>>, DbFault> {
    match keys::open(outside, link, Key::Kept).await {
        Ok(access) => Ok(Ok(access)),
        Err(Trouble::Db(fault)) => Err(fault),
        Err(Trouble::Service(fault)) => Ok(Err(Written::Not(fault))),
        Err(Trouble::SignedOut | Trouble::NotRegistered | Trouble::Replaced) => {
            let wait = not_yet(Service::Mailchimp, MAILCHIMP_ERASE, FaultKind::SignIn);
            Ok(Err(wait))
        }
    }
}

async fn erase_at_mailchimp(outside: Outside<'_>, errand: &ErrandRow) -> Result<Attempt, DbFault> {
    let id: Id<Connection> = read(&errand.place, "place")?;
    let (mut link, mut is_used) = (None, false);
    outside.store.look(&mut |repos| {
        link = repos.linked().link(&id)?;
        let here = std::slice::from_ref(&errand.reference);
        is_used = !repos.audience_links().people_at(here)?.is_empty();
        Ok(())
    })?;
    let Some(mut link) = link else {
        return Ok(Attempt::Done);
    };
    // Someone came back with the address, or has it now. What is there is theirs.
    if is_used {
        return Ok(Attempt::Done);
    }
    match link_hold(link.state) {
        Hold::Go => {}
        Hold::Gone => return Ok(Attempt::Done),
        Hold::Wait(kind) => return Ok(held(Service::Mailchimp, MAILCHIMP_ERASE, kind)),
    }
    let Some(list_id) = link.place.clone() else {
        return Ok(Attempt::Done);
    };
    let access = match mailchimp_access(outside, &mut link).await? {
        Ok(access) => access,
        Err(written) => return Ok(failed(written)),
    };
    let list = OurAudience {
        access: &access,
        id: &list_id,
    };
    let erased = outside.apps.mailchimp().erase(list, &errand.reference);
    Ok(judged(Some(erased.await)))
}

async fn erase_at_files(outside: Outside<'_>, errand: &ErrandRow) -> Result<Attempt, DbFault> {
    let parts: u32 = read(&errand.place, "place")?;
    let file: Id<StoredFile> = read(&errand.reference, "reference")?;
    Ok(judged(Some(
        crate::effects::delete(outside.files, &file, parts).await,
    )))
}

async fn do_errand(outside: Outside<'_>, errand: &ErrandRow) -> Result<Attempt, DbFault> {
    match errand.service {
        ErrandService::Stripe => erase_at_stripe(outside, errand).await,
        ErrandService::Mailchimp => erase_at_mailchimp(outside, errand).await,
        ErrandService::Twilio => erase_at_twilio(outside, errand).await,
        ErrandService::Files => erase_at_files(outside, errand).await,
    }
}

fn plan_one(
    (person, errand_id, at): (&Id<Person>, i64, Timestamp),
    (repos, ids): (&dyn Repos, &dyn IdSource),
) -> Result<(), DbFault> {
    let id = ids.next("eff");
    let id = id.parse().map_err(|_| DbFault::Corrupt { column: "id" })?;
    let effect = NewEffect {
        id,
        once_key: format!("erase-outside:{person}:{errand_id}:{}", at.as_millisecond()),
        lane: format!("erase:{person}"),
        effect: Effect::EraseOutside {
            person: person.clone(),
        },
        merchant: None,
        run_after: at,
        give_up_at: after(at, ERASE_OUTSIDE_FOR),
    };
    repos.effects().add(&effect, at)
}

/// Plans an errand for each person who still has one and nothing in flight.
pub(crate) fn plan_errands(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    for (person, errand_id) in repos.erasing().errand_people()? {
        let lane = format!("erase:{person}");
        if !repos.effects().is_busy(&lane)? {
            plan_one((&person, errand_id, ask.now), (repos, ask.ids))?;
        }
    }
    Ok(())
}

fn errands_of(outside: Outside<'_>, person: &Id<Person>) -> Result<Vec<ErrandRow>, DbFault> {
    let mut errands = Vec::new();
    outside.store.look(&mut |repos| {
        errands = repos.erasing().errands(person, ERRANDS_AT_ONCE)?;
        Ok(())
    })?;
    Ok(errands)
}

/// Plans the rest after the first batch, if there is any.
fn plan_after(outside: Outside<'_>, person: &Id<Person>) -> Result<(), DbFault> {
    let mut lowest = None;
    outside.store.look(&mut |repos| {
        lowest = repos
            .erasing()
            .errands(person, 1)?
            .first()
            .map(|one| one.id);
        Ok(())
    })?;
    let Some(errand_id) = lowest else {
        return Ok(());
    };
    let now = outside.clock.now();
    outside.store.change(&mut |repos| {
        plan_one((person, errand_id, now), (repos, outside.ids))?;
        Ok(Ending::Keep)
    })
}

/// Deletes what other companies still hold of a person who was erased.
pub(crate) async fn erase_outside(
    outside: Outside<'_>,
    person: &Id<Person>,
) -> Result<Written<()>, DbFault> {
    let errands = errands_of(outside, person)?;
    let now = outside.clock.now();
    let mut waiting = BTreeSet::new();
    let mut first = None;
    for errand in &errands {
        if waiting.contains(&errand.service) {
            continue;
        }
        match do_errand(outside, errand).await? {
            Attempt::Done => done_errand(outside, errand.id)?,
            Attempt::Failed { fault, is_held } => {
                mark_errand_failed(outside, errand.id, now)?;
                if is_held || stops_others(&fault) {
                    waiting.insert(errand.service);
                }
                first = first.or(Some(fault));
            }
        }
    }
    if let Some(fault) = first {
        return Ok(fault);
    }
    plan_after(outside, person)?;
    Ok(Written::Done(()))
}

fn done_errand(outside: Outside<'_>, errand_id: i64) -> Result<(), DbFault> {
    outside.store.change(&mut |repos| {
        repos.erasing().errand_done(errand_id)?;
        Ok(Ending::Keep)
    })
}

fn mark_errand_failed(outside: Outside<'_>, errand_id: i64, now: Timestamp) -> Result<(), DbFault> {
    outside.store.change(&mut |repos| {
        repos.erasing().errand_failed(errand_id, now)?;
        Ok(Ending::Keep)
    })
}

/// Whether this fault means that the service itself will not work in this run.
fn stops_others(fault: &Written<()>) -> bool {
    let is_stuck = |fault: &ServiceFault| {
        matches!(
            fault.kind,
            FaultKind::Down | FaultKind::RateLimited | FaultKind::SignIn
        )
    };
    match fault {
        Written::Done(()) => false,
        Written::Maybe(fault) | Written::Not(fault) => is_stuck(fault),
    }
}

/// Whether the person of a mailbox was erased while Mailchimp was being written to. If so, an
/// errand takes the place of the link.
pub(crate) fn forget_member(
    repos: &dyn Repos,
    root: &RootKey,
    (connection, now, address): (&Id<Connection>, Timestamp, &str),
) -> Result<bool, DbFault> {
    if !repos
        .audience_links()
        .people_at(&[address.to_owned()])?
        .is_empty()
    {
        return Ok(false);
    }
    let Some(person) = repos.erasing().marked(&email_mark(root, address))? else {
        return Ok(false);
    };
    repos.erasing().add_errand((
        &person,
        ErrandService::Mailchimp,
        connection.as_str(),
        address,
        now,
    ))?;
    repos
        .audience_links()
        .out_of_audience(connection, address)?;
    Ok(true)
}

fn marks_for(
    row: &DirectoryRow,
    imported: &[Imported],
    repos: &dyn Repos,
    root: &RootKey,
) -> Result<Vec<String>, Stop> {
    let mut marks: Vec<String> = imported
        .iter()
        .map(|(merchant, source, outside_id)| client_mark(root, merchant, source, outside_id))
        .collect();
    let givens = repos.erasing().given_names(&row.id)?;
    for contact in repos.directory().contacts(&row.id)? {
        let address = match &contact.reach {
            Reach::Email(email) => email.as_str(),
            Reach::Phone(phone) => phone.as_str(),
        };
        for given in &givens {
            marks.extend(address_mark(root, address, given));
        }
        if let Reach::Email(email) = &contact.reach {
            let holders = repos.imports().who_has(email)?;
            let only = holders.iter().all(|(id, _)| id == &row.id);
            if only {
                marks.push(email_mark(root, email.as_str()));
            }
        }
    }
    marks.sort();
    marks.dedup();
    Ok(marks)
}

fn erase(
    person: &Id<Person>,
    typed_name: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    let row = known(person, repos)?;
    if !is_named(
        typed_name,
        &row.details.name.given,
        &row.details.name.family,
    ) {
        return Err(Refusal::wrong("typed_name").into());
    }
    if !repos.erasing().unsettled(&row.id, ask.now)?.is_empty() {
        return Err(ProblemCode::NotSettled.into());
    }
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let called = words::erased_client(&company.default_locale).to_owned();
    let imported = repos.erasing().imported(&row.id)?;
    let marks = marks_for(&row, &imported, repos, &ask.secrets.root)?;
    let people = repos.joining().all_of(&row.id)?;
    let before = piece(ask.pieces, "who asks".to_owned(), 0, || {
        Standing::now(repos, ask)
    })?;
    let found = search::search(&people, &marks, repos, ask)?;
    // It may have taken a while, and what follows cannot be undone.
    before.check_same(&Standing::now(repos, ask)?)?;
    let erasure = Erasure {
        called,
        now: ask.now,
        marks,
    };
    for id in &people {
        repos.erasing().erase(id, &erasure)?;
    }
    found.forget(repos, ask)?;
    plan_errands(repos, ask)?;
    repos.jobs().hurry(JobName::ForgetArrivals, ask.now)?;
    repos.jobs().hurry(JobName::NoteErased, ask.now)?;
    crate::apart::note_erased(repos, ask.now)?;
    let event = DomainEvent::PersonErased { person: row.id };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Query for LookAtErasure {
    type Answer = ErasureLook;
    const FACTS: Facts = Facts {
        name: "look_at_erasure",
        path: "/api/v1/people/erasure",
        title: "What stands in the way of erasing a client",
        description: "What still has to be settled, and where their name stands in text that staff look at, before a client can be erased. It cannot be undone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        may_look()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ErasureLook, Stop> {
        let person = known(&self.person_id, repos)?.id;
        let unsettled = repos.erasing().unsettled(&person, ask.now)?;
        let mentions = repos
            .erasing()
            .mentions(&person, MOST)?
            .into_iter()
            .map(|row| Mention {
                r#in: row.kind,
                about: row.about,
            })
            .collect();
        Ok(ErasureLook {
            unsettled,
            mentions,
        })
    }
}

impl Command for ErasePerson {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "erase_person",
        path: "/api/v1/people/erase",
        title: "Erase a client",
        description: "Removes all that names a client, while the books stay and point to a record without details. It cannot be undone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SEARCHES_FIRST: bool = true;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            typed_name: "Ana Diaz".into(),
        }
    }

    fn needs(&self) -> Need {
        may_erase()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        erase(&self.person_id, self.typed_name.as_typed(), repos, ask)
    }
}

impl Query for LookAtMyErasure {
    type Answer = MyErasureLook;
    const FACTS: Facts = Facts {
        name: "look_at_my_erasure",
        path: "/api/v1/me/erasure",
        title: "What stands in the way of erasing me",
        description: "What a client still has to settle before they can erase their own record.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyErasureLook, Stop> {
        let person = ask.person()?;
        let unsettled = repos.erasing().unsettled(person, ask.now)?;
        Ok(MyErasureLook { unsettled })
    }
}

impl Command for EraseMe {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "erase_me",
        path: "/api/v1/me/erase",
        title: "Erase my record",
        description: "Removes all that names the person who asks, while the books stay and point to a record without details. It cannot be undone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SEARCHES_FIRST: bool = true;

    fn example() -> Self {
        Self {
            typed_name: "Ana Diaz".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?.clone();
        erase(&person, self.typed_name.as_typed(), repos, ask)
    }

    fn session(_done: &Done) -> SessionChange {
        SessionChange::End
    }
}

impl Query for ListErasures {
    type Answer = Erasures;
    const FACTS: Facts = Facts {
        name: "list_erasures",
        path: "/api/v1/erasures",
        title: "Who was erased",
        description: "The last clients whose records were erased, the newest first, and the services that still hold them.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        may_look()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Erasures, Stop> {
        let items = repos
            .erasing()
            .list(MOST)?
            .into_iter()
            .map(|row| ErasureInfo {
                person_id: row.person_id,
                erased_at: row.erased_at,
                open_at: row.open_at,
                is_kept: row.is_kept,
            })
            .collect();
        Ok(Erasures { items })
    }
}
