//! Emails that send themselves: what a studio wants to say, and whether each is on.

use openmind_contract::typed::Line;
use std::collections::{BTreeMap, BTreeSet};

use jiff::{SignedDuration, Timestamp};
use openmind_contract::auto_emails::{
    AnswerCount, AutoEmailInfo, AutoEmailReach, AutoEmails, AutoGift, AutoLetter, ChangeAutoEmail,
    CountAutoEmail, TurnAutoEmail,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::auto_email::{AskedOn, AutoOffer, Occasion, can_fill, is_true, may_get};
use openmind_core::id::{Id, Merchant, Studio};
use openmind_core::studio::StudioState;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::auto_emails::{AnsweredAuto, AutoEmailRow, NearClient, SentAuto};
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::auto_sending::{Asking, all_near, client};
use super::campaigns::MOST_LANGUAGES;
use super::{about_studio, email_pictures, kept, makes, own_studios, scope, sending};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::passes::right_of;
use crate::pieces::{at_once, piece, room, walk};

mod usual;

/// How far back the screen looks.
const A_MONTH: i32 = 30;
/// And for answers, because there are fewer.
const A_SEASON: i32 = 90;
const MOST_ANSWERS: usize = 8;
/// All that one client did is read as fast as so many sessions with their bookings.
const ONE_CLIENT: u32 = 10;

/// The rules of a studio where the caller may do this, by its merchant.
pub(super) fn open(
    studio: &Id<Studio>,
    permission: Permission,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Merchant>, Stop> {
    let rules = repos.places().rules(studio)?.ok_or(ProblemCode::NotFound)?;
    let need = Need::Can(permission, scope(Some(studio)));
    let may = ask.actor.meets(&need).is_ok();
    may.then_some(rules.merchant)
        .ok_or_else(|| ProblemCode::NotAllowed.into())
}

/// As the studio wants it, or as it is until someone changes it.
pub(super) fn setting(
    (studio, occasion): (&Id<Studio>, Occasion),
    rows: &[AutoEmailRow],
    repos: &dyn Repos,
) -> Result<AutoEmailRow, Stop> {
    let mut rows = rows.iter();
    if let Some(row) = rows.find(|row| row.studio == *studio && row.occasion == occasion) {
        return Ok(row.clone());
    }
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    Ok(AutoEmailRow {
        studio: studio.clone(),
        occasion,
        is_on: false,
        number: occasion.usual_number(),
        link: None,
        letters: usual::letters(occasion, &company.default_locale),
        pictures: Vec::new(),
        offer: None,
        origin: None,
        approved_by: None,
        version: 0,
    })
}

/// What came of them.
struct Counts {
    sent: Vec<SentAuto>,
    answered: Vec<AnsweredAuto>,
}

fn info(row: AutoEmailRow, Counts { sent, answered }: &Counts) -> AutoEmailInfo {
    let mut taken = 0;
    let mut answers = Vec::new();
    let is_own = |one: &&AnsweredAuto| one.studio == row.studio && one.occasion == row.occasion;
    for AnsweredAuto { answer, count, .. } in answered.iter().filter(is_own) {
        let count = *count;
        match answer.clone() {
            Some(answer) => answers.push(AnswerCount { answer, count }),
            None => taken = count,
        }
    }
    let mut sent = sent.iter();
    let own = sent.find(|sent| sent.studio == row.studio && sent.occasion == row.occasion);
    let numbers = row.occasion.numbers();
    AutoEmailInfo {
        studio_id: row.studio,
        occasion: row.occasion,
        is_on: row.is_on,
        needs_a_yes: row.occasion.needs_a_yes(),
        number: row.number,
        least: *numbers.start(),
        most: *numbers.end(),
        link: row.link,
        letters: row.letters,
        pictures: row.pictures,
        offer: row.offer,
        taken,
        answered: answers,
        sent: own.map_or(0, |sent| sent.count),
        version: row.version,
    }
}

fn save(row: &AutoEmailRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    kept(repos.auto_emails().set(row)?)?;
    let event = DomainEvent::AutoEmailChanged {
        studio: row.studio.clone(),
        occasion: row.occasion,
        is_on: row.is_on,
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn ago(days: i32, now: Timestamp) -> Timestamp {
    let span = SignedDuration::from_hours(i64::from(days).saturating_mul(24));
    now.checked_sub(span).unwrap_or(Timestamp::MIN)
}

/// What a studio can give away: visits and packs of its own books.
fn gifts(studio: &Id<Studio>, repos: &dyn Repos) -> Result<Vec<AutoGift>, DbFault> {
    let Some(rules) = repos.places().rules(studio)? else {
        return Ok(Vec::new());
    };
    let all = repos.products().all()?.into_iter();
    let own = all.filter(|row| row.merchant == rules.merchant && right_of(&row.terms).is_some());
    let gift = |row: ProductRow| {
        let names = row
            .copy
            .into_iter()
            .map(|(name, copy)| (name, copy.name.into_typed()));
        AutoGift {
            studio_id: studio.clone(),
            product_id: row.id,
            name: names.collect(),
        }
    };
    Ok(own.map(gift).collect())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListAutoEmails {}

impl Query for ListAutoEmails {
    type Answer = AutoEmails;
    const FACTS: Facts = Facts {
        name: "list_auto_emails",
        path: "/api/v1/marketing/auto-emails",
        title: "Emails that send themselves",
        description: "The emails that go to one client by themselves, such as after a first visit or before a pass ends: their words, when each is due, whether it is on, and how many went out in the last 30 days.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AutoEmails, Stop> {
        let rows = repos.auto_emails().settings()?;
        let counts = Counts {
            sent: repos.auto_emails().sent(ago(A_MONTH, ask.now))?,
            answered: repos.auto_emails().answered(ago(A_SEASON, ask.now))?,
        };
        let (mut items, mut given) = (Vec::new(), Vec::new());
        for studio in own_studios(repos, ask)? {
            for occasion in SHOWN {
                let row = setting((&studio, occasion), &rows, repos)?;
                items.push(info(row, &counts));
            }
            given.extend(gifts(&studio, repos)?);
        }
        Ok(AutoEmails {
            items,
            can_send: ask.sends_marketing,
            gifts: given,
        })
    }
}

/// In the order in which a client gets to know them.
const SHOWN: [Occasion; 7] = [
    Occasion::FirstVisit,
    Occasion::PassEndsSoon,
    Occasion::PassEndsLast,
    Occasion::StayedAway,
    Occasion::FreeClass,
    Occasion::BringFriend,
    Occasion::Review,
];

impl Query for CountAutoEmail {
    type Answer = AutoEmailReach;
    const FACTS: Facts = Facts {
        name: "count_auto_email",
        path: "/api/v1/marketing/auto-emails/reach",
        title: "How many an email that sends itself would have reached",
        description: "About how many people one of these emails would have been for in the last 30 days, with its number as saved, and how many of them would have got it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            occasion: Occasion::FirstVisit,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_studio(&self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AutoEmailReach, Stop> {
        let merchant = open(&self.studio_id, Permission::MarketingEdit, repos, ask)?;
        let rows = repos.auto_emails().settings()?;
        let own = setting((&self.studio_id, self.occasion), &rows, repos)?;
        let studios = repos.places().studios()?.into_iter();
        let mut studios = studios.filter(|studio| studio.id == self.studio_id);
        let zone = studios.next().ok_or(ProblemCode::NotFound)?.time_zone;
        let asked = AskedOn {
            today: zone.day(ask.now),
            // A studio that is about to move here wants to know too.
            live_on: jiff::civil::Date::MIN,
            back: A_MONTH,
        };
        let asking = Asking {
            merchant: &merchant,
            now: ask.now,
            asked,
        };
        let one = (own.occasion, own.number);
        let pieces = ask.pieces;
        let look = || all_near(asking, one, repos);
        let people = piece(pieces, "near".to_owned(), at_once(pieces), look)?;
        let counted = walk(pieces, "reach", |(looked, reach): &mut (usize, _)| {
            let Some(person) = people.get(*looked) else {
                return Ok::<_, DbFault>(false);
            };
            room(pieces, ONE_CLIENT)?;
            if let Some(client) = client(asking, person, repos)?
                && client.studio.as_ref() == Some(&self.studio_id)
            {
                count(&client, one, asked, reach);
            }
            *looked = looked.saturating_add(1);
            Ok(true)
        })?;
        Ok(counted.1)
    }
}

fn count(
    client: &NearClient,
    (occasion, number): (Occasion, u16),
    asked: AskedOn,
    reach: &mut AutoEmailReach,
) {
    if is_true(occasion, number, &client.facts, asked) {
        let gets_it = client.has_mailbox && may_get(occasion, &client.facts);
        reach.people = reach.people.saturating_add(1);
        reach.emails = reach.emails.saturating_add(u32::from(gets_it));
    }
}

struct Written {
    link: Option<String>,
    letters: BTreeMap<String, AutoLetter>,
}

/// The answers of one language, each once.
fn answers(letter: &AutoLetter, occasion: Occasion, form: &mut Form) -> Vec<Line<1, 80>> {
    let field = "letters.answers";
    let given = &letter.answers;
    let most = if occasion.asks() { MOST_ANSWERS } else { 0 };
    form.check(field, given.len() <= most);
    let kept = given.iter().map(|answer| form.words(field, answer));
    let kept: Vec<_> = kept.collect();
    let once: BTreeSet<_> = kept.iter().collect();
    form.check(field, once.len() == kept.len());
    kept.into_iter().map(Line::from).collect()
}

/// Whether this studio can give what the email is to offer.
fn can_give(change: &ChangeAutoEmail, repos: &dyn Repos) -> Result<bool, DbFault> {
    let Some(offer) = &change.offer else {
        return Ok(change.occasion != Occasion::FreeClass);
    };
    let is_there = match offer {
        AutoOffer::FreeClass { product_id } => gifts(&change.studio_id, repos)?
            .iter()
            .any(|gift| gift.product_id == *product_id),
        AutoOffer::MoreDays { .. } => true,
    };
    Ok(is_there && change.occasion.can_offer(offer))
}

/// The words as they are kept.
fn written(change: &ChangeAutoEmail, repos: &dyn Repos) -> Result<Written, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let occasion = change.occasion;
    let mut form = Form::default();
    form.check("number", occasion.numbers().contains(&change.number));
    let has_link = occasion == Occasion::Review;
    form.check("link", has_link == change.link.is_some());
    let link = form.link("link", &change.link);
    form.languages("letters", &change.letters, &company.default_locale);
    form.check("letters", change.letters.len() <= MOST_LANGUAGES);
    let mut counts = change.letters.values().map(|letter| letter.answers.len());
    let first = counts.next();
    form.check("letters.answers", counts.all(|count| Some(count) == first));
    form.check("offer", can_give(change, repos)?);
    let mut kept = BTreeMap::new();
    for (language, letter) in &change.letters {
        let subject = form.words("letters.subject", &letter.subject);
        let text = form.words("letters.text", &letter.text);
        let button = form.words("letters.button", &letter.button);
        form.check("letters.subject", can_fill(occasion, &subject));
        form.check("letters.text", can_fill(occasion, &text));
        let letter = AutoLetter {
            subject: subject.into(),
            text: text.into(),
            button: button.into(),
            answers: answers(letter, occasion, &mut form),
        };
        kept.insert(language.clone(), letter);
    }
    email_pictures::check(&mut form, &change.pictures, repos)?;
    form.finish()?;
    Ok(Written {
        link,
        letters: kept,
    })
}

impl Command for ChangeAutoEmail {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_auto_email",
        path: "/api/v1/marketing/auto-emails/change",
        title: "Change an email that sends itself",
        description: "Replaces the words of an email that sends itself, in each language, and when it is due. If it was on, it is off after it, until someone who may approve has seen it and turns it on again.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        let letter = AutoLetter {
            subject: "Thank you for coming".into(),
            text: "Hi {name},\n\nIt was good to meet you.".into(),
            button: "See the next classes".into(),
            answers: vec!["Time for myself".into()],
        };
        Self {
            studio_id: Id::example(1),
            occasion: Occasion::FirstVisit,
            number: 2,
            link: None,
            letters: BTreeMap::from([("en".to_owned(), letter)]),
            pictures: Vec::new(),
            offer: None,
            version: 0,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_studio(&self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        open(&self.studio_id, Permission::MarketingEdit, repos, ask)?;
        let Written { link, letters } = written(self, repos)?;
        let row = AutoEmailRow {
            studio: self.studio_id.clone(),
            occasion: self.occasion,
            is_on: false,
            number: self.number,
            link,
            letters,
            pictures: self.pictures.clone(),
            offer: self.offer.clone(),
            origin: None,
            approved_by: None,
            version: self.version,
        };
        save(&row, repos, ask)
    }
}

/// Whether clients of the merchant get something for a friend now.
pub(super) fn rewards_friends(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let mut offers = repos.referrals().offers()?.into_iter();
    Ok(offers.any(|offer| offer.is_on && offer.merchant == *merchant))
}

/// Whether what an email gives away is there. It may have been taken off the list since.
pub(super) fn still_gives(row: &AutoEmailRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    match &row.offer {
        Some(AutoOffer::FreeClass { product_id }) => {
            let mut all = repos.products().all()?.into_iter();
            Ok(all.any(|product| product.id == *product_id))
        }
        Some(AutoOffer::MoreDays { .. }) => Ok(true),
        None => Ok(row.occasion != Occasion::FreeClass),
    }
}

/// While the old system still says who has what, nobody is written to for it and nothing is given.
pub(super) fn check_all_live(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<(), Stop> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let is_live = merchants.any(|row| row.id == *merchant && row.all_live_from().is_some());
    Ok(is_live.then_some(()).ok_or(ProblemCode::NotLive)?)
}

/// What has to be there before it can go out.
fn check_ready(
    row: &AutoEmailRow,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if !ask.sends_marketing {
        return Err(ProblemCode::NoMarketingEmail.into());
    }
    check_all_live(merchant, repos)?;
    let mut studios = repos.places().studios()?.into_iter();
    let is_open = |one: &StudioRow| one.id == row.studio && one.state == StudioState::Open;
    if !studios.any(|one| is_open(&one)) {
        return Err(ProblemCode::WrongMoment.into());
    }
    sending::ending_of(&row.studio, repos)?.ok_or(ProblemCode::NoPostalAddress)?;
    email_pictures::check_ready(&row.pictures, repos)?;
    let lacks_offer = row.occasion == Occasion::BringFriend && !rewards_friends(merchant, repos)?;
    let lacks_link = row.occasion == Occasion::Review && row.link.is_none();
    let lacks_gift = row.occasion == Occasion::FreeClass && !still_gives(row, repos)?;
    let lacking = [
        ("occasion", lacks_offer),
        ("link", lacks_link),
        ("offer", lacks_gift),
    ];
    match lacking.into_iter().find(|(_, lacks)| *lacks) {
        Some((field, _)) => Err(Refusal::wrong(field).into()),
        None => Ok(()),
    }
}

impl Command for TurnAutoEmail {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "turn_auto_email",
        path: "/api/v1/marketing/auto-emails/turn",
        title: "Turn an email that sends itself on or off",
        description: "Turns it on as it is, so that it goes out by itself from the next day on, or off, which also stops those that wait. An email about a friend needs an offer for bringing one, and one about a review needs its link. One that gives something away can be turned on only by someone who may give passes.",
        from: CalledFrom::OwnPages,
        // Whoever turns one on has seen its words and whom it would have reached, and a proposal shows
        // neither.
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesThere;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            occasion: Occasion::FirstVisit,
            is_on: true,
            version: 0,
        }
    }

    fn needs(&self) -> Need {
        if self.is_on {
            Need::CanSomewhere(Permission::MarketingApprove)
        } else {
            makes()
        }
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let place = about_studio(&self.studio_id, repos)?;
        if place.places.is_empty() {
            return Ok(About::default());
        }
        let rows = repos.auto_emails().settings()?;
        let row = setting((&self.studio_id, self.occasion), &rows, repos)?;
        let permission = if self.is_on {
            Permission::MarketingApprove
        } else {
            Permission::MarketingEdit
        };
        let mut permissions = vec![permission];
        if self.is_on && row.offer.is_some() {
            permissions.push(Permission::PassesAdjust);
        }
        Ok(About {
            places: place.places,
            ..about::takes(permissions, self.risk())
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let permission = if self.is_on {
            Permission::MarketingApprove
        } else {
            Permission::MarketingEdit
        };
        let merchant = open(&self.studio_id, permission, repos, ask)?;
        let rows = repos.auto_emails().settings()?;
        let row = setting((&self.studio_id, self.occasion), &rows, repos)?;
        let row = AutoEmailRow {
            is_on: self.is_on,
            origin: self.is_on.then(|| ask.origin.to_owned()),
            approved_by: self.is_on.then(|| ask.person().cloned()).transpose()?,
            version: self.version,
            ..row
        };
        if self.is_on && row.offer.is_some() {
            // It gives away what they could give by hand.
            open(&self.studio_id, Permission::PassesAdjust, repos, ask)?;
        }
        if self.is_on {
            check_ready(&row, &merchant, repos, ask)?;
        }
        save(&row, repos, ask)
    }
}
