//! What a guest of a webinar gets who stayed long enough: a pass, once in a lifetime. How it went
//! stands only in an email to them, so nobody learns here who is a client.

use openmind_core::consent::{ConsentState, Evidence};
use openmind_core::contact::NotAnAddress;
use openmind_core::id::{Id, LiveEvent, Person};
use openmind_core::keys::Purpose;
use openmind_core::online::{ClaimState, Claimant, LiveLetter, settle_claim};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::products::ProductRow;

use super::plans;
use crate::action::{Ask, Stop};
use crate::{consents, passes, sign_in};

/// Their record here, a new one if there is none. Only for someone who opened the link that was sent
/// to the address, so the mailbox is theirs.
pub(super) fn adopt(
    guest: &mut LiveGuestRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    let known = match &guest.person {
        Some(person) => Some(person.clone()),
        None => repos.people().who_signs_in(&guest.email)?,
    };
    let person = match known {
        Some(person) => person,
        None => added(guest, repos, ask)?,
    };
    guest.person = Some(person.clone());
    note_news(guest, &person, repos, ask)?;
    repos.live().keep_guest(guest)?;
    Ok(person)
}

fn added(guest: &LiveGuestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Id<Person>, Stop> {
    let name = PersonName {
        given: guest.given_name.clone(),
        family: guest.family_name.clone(),
    };
    let person = sign_in::add_person(repos, ask, name, &guest.email, Some(ask.now))?;
    let people = repos.people();
    people.set_language(&person, &guest.language, ask.now)?;
    Ok(person)
}

/// What they said later, such as at the end of an email, counts more.
fn note_news(
    guest: &LiveGuestRow,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(yes) = &guest.news else {
        return Ok(());
    };
    let now = repos.consents().marketing_email(person)?;
    if now.is_some_and(|now| now.state == ConsentState::Granted || now.at >= yes.at) {
        return Ok(());
    }
    let said = (ConsentState::Granted, Evidence::SignUp);
    consents::note(person, said, (ask.actor, yes.at), repos)
}

fn product_of(event: &LiveEventRow, repos: &dyn Repos) -> Result<Option<ProductRow>, DbFault> {
    let Some(gift) = &event.gift else {
        return Ok(None);
    };
    let mut products = repos.products().all()?.into_iter();
    let product = products.find(|row| row.id == gift.product_id);
    Ok(product.filter(|row| passes::right_of(&row.terms).is_some()))
}

/// The name of what they get, in each language.
pub(super) fn name_of(
    event: &LiveEventRow,
    repos: &dyn Repos,
) -> Result<std::collections::BTreeMap<String, String>, DbFault> {
    let product = product_of(event, repos)?;
    let copy = product.map(|row| row.copy).unwrap_or_default().into_iter();
    Ok(copy
        .map(|(language, copy)| (language, copy.name.into_typed()))
        .collect())
}

/// Also when they are known by the plain form of the address that they came with.
fn is_client(person: &Id<Person>, mailbox: &str, repos: &dyn Repos) -> Result<bool, DbFault> {
    if repos.orders().is_known(person)? {
        return Ok(true);
    }
    let other = match mailbox.parse() {
        Ok(plain) => repos.people().who_signs_in(&plain)?,
        Err(NotAnAddress) => None,
    };
    other.map_or(Ok(false), |other| repos.orders().is_known(&other))
}

/// Decides about someone who asked for it, as far as that can be known by now.
pub(super) fn settle(
    event: &LiveEventRow,
    guest: &mut LiveGuestRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let (Some((ClaimState::Asked, asked_at)), Some(gift)) = (guest.claim, &event.gift) else {
        return Ok(());
    };
    let Some(product) = product_of(event, repos)? else {
        return Ok(());
    };
    let person = adopt(guest, repos, ask)?;
    let mailbox = guest.email.mailbox();
    let hash = ask.secrets.root.mark_text(Purpose::AddressHash, &mailbox);
    let who = Claimant {
        minutes: guest.minutes.unwrap_or(0),
        // Without a record nobody is told no. Staff hear that someone waits.
        is_final: event.counted_at.is_some() && guest.minutes.is_some(),
        is_client: is_client(&person, &mailbox, repos)?,
        had_one: repos.live().had_gift(&person, &hash)?,
    };
    let state = settle_claim(who, gift.stays_for.get(), gift.only_new);
    if !state.is_settled() {
        return Ok(());
    }
    if state == ClaimState::Given {
        passes::office::give(person.clone(), product, repos, ask)?;
        repos.live().note_gift(&person, &hash, ask.now)?;
    }
    guest.claim = Some((state, asked_at));
    repos.live().keep_guest(guest)?;
    let letter = if state == ClaimState::Given {
        LiveLetter::Gift
    } else {
        LiveLetter::NoGift
    };
    // After a restore they may ask, and hear of it, once more.
    let nth = asked_at.as_second();
    plans::letter((event, guest), (letter, nth), ask.now, (repos, ask))?;
    Ok(())
}

/// Looks at the record of the room at once, for someone who asks while it goes on.
pub(super) fn look_early(
    event: &Id<LiveEvent>,
    guest: &LiveGuestRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let once = format!("count_live_guests:{event}:for:{}", guest.id);
    plans::count_at(event, (0, once), ask.now, (repos, ask))
}
