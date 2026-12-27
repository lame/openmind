//! Emails that send themselves: what a studio wants to say, and whether each is on.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::auto_emails::{
    AutoEmailInfo, AutoEmailReach, AutoEmails, AutoLetter, ChangeAutoEmail, CountAutoEmail,
    TurnAutoEmail,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::auto_email::{AskedOn, Occasion, can_fill, is_true, may_get};
use openmind_core::id::{Id, Merchant, Studio};
use openmind_core::studio::StudioState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::auto_emails::{AutoEmailRow, SentAuto};
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::auto_sending::{Asking, near};
use super::campaigns::{LONGEST_SUBJECT, LONGEST_TEXT, MOST_LANGUAGES, check_live};
use super::{kept, makes, own_studios, scope, sending};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::Form;

mod usual;

const LONGEST_BUTTON: usize = 60;
/// How far back the screen looks.
const A_MONTH: i32 = 30;

/// The rules of a studio where the caller may do this, by its merchant.
fn open(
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
fn setting(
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
        origin: None,
        approved_by: None,
        version: 0,
    })
}

fn info(row: AutoEmailRow, sent: &[SentAuto]) -> AutoEmailInfo {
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

fn a_month_ago(now: Timestamp) -> Timestamp {
    let month = SignedDuration::from_hours(i64::from(A_MONTH).saturating_mul(24));
    now.checked_sub(month).unwrap_or(Timestamp::MIN)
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
        let sent = repos.auto_emails().sent(a_month_ago(ask.now))?;
        let mut items = Vec::new();
        for studio in own_studios(repos, ask)? {
            for occasion in SHOWN {
                let row = setting((&studio, occasion), &rows, repos)?;
                items.push(info(row, &sent));
            }
        }
        Ok(AutoEmails {
            items,
            can_send: ask.sends_marketing,
        })
    }
}

/// In the order in which a client gets to know them.
const SHOWN: [Occasion; 6] = [
    Occasion::FirstVisit,
    Occasion::PassEndsSoon,
    Occasion::PassEndsLast,
    Occasion::StayedAway,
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

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            occasion: Occasion::FirstVisit,
        }
    }

    fn needs(&self) -> Need {
        makes()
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
        let mut reach = AutoEmailReach::default();
        for client in near(asking, &[one], repos)? {
            let is_ours = client.studio.as_ref() == Some(&self.studio_id);
            if is_ours && is_true(one.0, one.1, &client.facts, asked) {
                let gets_it = client.has_mailbox && may_get(one.0, &client.facts);
                reach.people = reach.people.saturating_add(1);
                reach.emails = reach.emails.saturating_add(u32::from(gets_it));
            }
        }
        Ok(reach)
    }
}

struct Written {
    link: Option<String>,
    letters: BTreeMap<String, AutoLetter>,
}

/// The words as they are kept.
fn written(change: &ChangeAutoEmail, repos: &dyn Repos) -> Result<Written, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let occasion = change.occasion;
    let mut form = Form::default();
    form.check("number", occasion.numbers().contains(&change.number));
    let has_link = occasion == Occasion::Review;
    form.check("link", has_link == change.link.is_some());
    let link = form.web_address("link", change.link.as_deref());
    form.languages("letters", &change.letters, &company.default_locale);
    form.check("letters", change.letters.len() <= MOST_LANGUAGES);
    let mut kept = BTreeMap::new();
    for (language, letter) in &change.letters {
        let subject = form.text("letters.subject", &letter.subject, LONGEST_SUBJECT);
        let text = form.lines("letters.text", &letter.text, LONGEST_TEXT);
        form.must_be_there("letters.text", &text);
        let button = form.text("letters.button", &letter.button, LONGEST_BUTTON);
        form.check("letters.subject", can_fill(occasion, &subject));
        form.check("letters.text", can_fill(occasion, &text));
        let letter = AutoLetter {
            subject,
            text,
            button,
        };
        kept.insert(language.clone(), letter);
    }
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

    fn example() -> Self {
        let letter = AutoLetter {
            subject: "Thank you for coming".to_owned(),
            text: "Hi {name},\n\nIt was good to meet you.".to_owned(),
            button: "See the next classes".to_owned(),
        };
        Self {
            studio_id: Id::example(1),
            occasion: Occasion::FirstVisit,
            number: 2,
            link: None,
            letters: BTreeMap::from([("en".to_owned(), letter)]),
            version: 0,
        }
    }

    fn needs(&self) -> Need {
        makes()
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
    check_live(merchant, repos)?;
    let mut studios = repos.places().studios()?.into_iter();
    let is_open = |one: &StudioRow| one.id == row.studio && one.state == StudioState::Open;
    if !studios.any(|one| is_open(&one)) {
        return Err(ProblemCode::WrongMoment.into());
    }
    sending::ending_of(&row.studio, repos)?.ok_or(ProblemCode::NoPostalAddress)?;
    let lacks_offer = row.occasion == Occasion::BringFriend && !rewards_friends(merchant, repos)?;
    let lacks_link = row.occasion == Occasion::Review && row.link.is_none();
    match (lacks_offer, lacks_link) {
        (true, _) => Err(Refusal::wrong("occasion").into()),
        (_, true) => Err(Refusal::wrong("link").into()),
        (false, false) => Ok(()),
    }
}

impl Command for TurnAutoEmail {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "turn_auto_email",
        path: "/api/v1/marketing/auto-emails/turn",
        title: "Turn an email that sends itself on or off",
        description: "Turns it on as it is, so that it goes out by itself from the next day on, or off, which also stops those that wait. An email about a friend needs an offer for bringing one, and one about a review needs its link.",
        from: CalledFrom::OwnPages,
        // Whoever turns one on has seen its words and whom it would have reached, and a proposal shows
        // neither.
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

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
        if self.is_on {
            check_ready(&row, &merchant, repos, ask)?;
        }
        save(&row, repos, ask)
    }
}
