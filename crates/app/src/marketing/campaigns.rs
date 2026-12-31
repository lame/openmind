//! Emails to groups of clients: written by a marketer, approved for a time by someone who may.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::campaigns::{
    Audience, AudienceCounts, AudienceOf, CampaignCounts, CampaignCreated, CampaignInfo,
    CampaignLetter, Campaigns, CancelCampaign, ChangeCampaign, CountAudience, CreateCampaign,
    ScheduleCampaign,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::campaign::{CampaignState, CampaignStep};
use openmind_core::id::{Campaign, Id, MediaItem, Merchant, Service, Studio, Tag};
use openmind_core::merchant::MerchantState;
use openmind_core::sign_in::after;
use openmind_ports::decide::About;
use openmind_ports::repos::campaigns::{CampaignRow, Moment};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{about_audience, about_campaign, check_plan, email_pictures, kept, makes, sending};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_NAME};
use crate::passes::worth::earliest_today;

pub(super) const LONGEST_SUBJECT: usize = 150;
pub(super) const LONGEST_TEXT: usize = 10_000;
const MOST_TAGS: usize = 50;
const MOST_SERVICES: usize = 50;
const MOST_DAYS: u16 = 3650;
const MOST_VISITS: u16 = 10_000;
pub(super) const MOST_LANGUAGES: usize = 10;
const MOST_LISTED: u16 = 200;
/// A click takes a moment, and clocks differ.
const JUST_NOW: SignedDuration = SignedDuration::from_mins(5);
const A_YEAR: SignedDuration = SignedDuration::from_hours(24 * 366);

/// Whether the caller may do this for this studio, and for everyone if the email is for them.
fn may(permission: Permission, studio: &Id<Studio>, of: AudienceOf, ask: &Ask<'_>) -> bool {
    let scope = match of {
        AudienceOf::Studio => Scope::Studio(studio.clone()),
        AudienceOf::Company => Scope::Company,
    };
    ask.actor.meets(&Need::Can(permission, scope)).is_ok()
}

fn check_may(
    permission: Permission,
    (studio, of): (&Id<Studio>, AudienceOf),
    ask: &Ask<'_>,
) -> Result<(), ProblemCode> {
    let may = may(permission, studio, of, ask);
    may.then_some(()).ok_or(ProblemCode::NotAllowed)
}

/// The email, for someone who may do this with it.
pub(super) fn open(
    id: &Id<Campaign>,
    permission: Permission,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<CampaignRow, Stop> {
    let row = repos.campaigns().get(id)?.ok_or(ProblemCode::NotFound)?;
    check_may(permission, (&row.studio, row.audience.of), ask)?;
    Ok(row)
}

fn step(row: &mut CampaignRow, step: CampaignStep) -> Result<(), ProblemCode> {
    row.state = row
        .state
        .after(step)
        .map_err(|_| ProblemCode::WrongMoment)?;
    Ok(())
}

fn save(row: &CampaignRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    kept(repos.campaigns().change(row)?)?;
    note(row, repos, ask)
}

fn note(row: &CampaignRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::CampaignChanged {
        campaign: row.id.clone(),
        state: row.state,
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

/// The name and the words, as they are kept.
struct Written {
    name: String,
    letters: BTreeMap<String, CampaignLetter>,
}

/// The numbers of a group, each with the least and the most it can be.
fn numbers(audience: &Audience) -> [(&'static str, Option<u16>, u16, u16); 7] {
    let within = audience.visited_within_days;
    let first = audience.first_visit_within_days;
    let ends = audience.pass_ends_within_days;
    let left = audience.max_visits_left;
    // Who came five times at least and twice at most is nobody.
    let fewest = audience.min_visits.unwrap_or(0);
    [
        ("audience.visited_within_days", within, 1, MOST_DAYS),
        (
            "audience.away_for_days",
            audience.away_for_days,
            1,
            MOST_DAYS,
        ),
        ("audience.first_visit_within_days", first, 1, MOST_DAYS),
        ("audience.pass_ends_within_days", ends, 0, MOST_DAYS),
        ("audience.max_visits_left", left, 1, MOST_VISITS),
        ("audience.min_visits", audience.min_visits, 1, MOST_VISITS),
        (
            "audience.max_visits",
            audience.max_visits,
            fewest,
            MOST_VISITS,
        ),
    ]
}

/// What the email asked for before stays allowed, also when the tag or the class was removed since.
fn check_audience(
    form: &mut Form,
    (audience, before): (&Audience, &Audience),
    repos: &dyn Repos,
) -> Result<(), Stop> {
    for (field, number, least, most) in numbers(audience) {
        let fits = number.is_none_or(|number| (least..=most).contains(&number));
        form.check(field, fits);
    }
    let tags = repos.tags().all()?;
    let fits = |ids: &[Id<Tag>], before: &[Id<Tag>]| {
        let known = |id: &Id<Tag>| before.contains(id) || tags.iter().any(|tag| tag.id == *id);
        ids.len() <= MOST_TAGS && ids.iter().all(known)
    };
    let with = fits(&audience.tag_ids, &before.tag_ids);
    form.check("audience.tag_ids", with);
    let without = fits(&audience.without_tag_ids, &before.without_tag_ids);
    form.check("audience.without_tag_ids", without);
    let services = repos.services().all()?;
    let known = |id: &Id<Service>| {
        before.service_ids.contains(id) || services.iter().any(|service| service.id == *id)
    };
    let asked = &audience.service_ids;
    let fits = asked.len() <= MOST_SERVICES && asked.iter().all(known);
    form.check("audience.service_ids", fits);
    Ok(())
}

fn written(
    (name, letters): (&str, &BTreeMap<String, CampaignLetter>),
    pictures: &[Id<MediaItem>],
    audiences: (&Audience, &Audience),
    repos: &dyn Repos,
) -> Result<Written, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let mut form = Form::default();
    let name = form.text("name", name, LONGEST_NAME);
    form.languages("letters", letters, &company.default_locale);
    form.check("letters", letters.len() <= MOST_LANGUAGES);
    let mut kept = BTreeMap::new();
    for (language, letter) in letters {
        let subject = form.text("letters.subject", &letter.subject, LONGEST_SUBJECT);
        let text = form.lines("letters.text", &letter.text, LONGEST_TEXT);
        form.must_be_there("letters.text", &text);
        kept.insert(language.clone(), CampaignLetter { subject, text });
    }
    check_audience(&mut form, audiences, repos)?;
    email_pictures::check(&mut form, pictures, repos)?;
    form.finish()?;
    Ok(Written {
        name,
        letters: kept,
    })
}

fn info((row, people): (CampaignRow, CampaignCounts)) -> CampaignInfo {
    CampaignInfo {
        campaign_id: row.id,
        studio_id: row.studio,
        plan_id: row.plan,
        name: row.name,
        audience: row.audience,
        letters: row.letters,
        pictures: row.pictures,
        state: row.state,
        send_at: row.send_at,
        author_id: row.author,
        approved_by: row.approved_by,
        people,
        version: row.version,
    }
}

fn example_letters() -> BTreeMap<String, CampaignLetter> {
    let letter = CampaignLetter {
        subject: "Our spring schedule is here".to_owned(),
        text: "Hi {name},\n\nThe new classes start on Monday.".to_owned(),
    };
    BTreeMap::from([("en".to_owned(), letter)])
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListCampaigns {}

impl Query for ListCampaigns {
    type Answer = Campaigns;
    const FACTS: Facts = Facts {
        name: "list_campaigns",
        path: "/api/v1/marketing/campaigns",
        title: "Emails to clients",
        description: "The newest emails to groups of clients, with their words, who they are for, and how many people they went to.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Campaigns, Stop> {
        let studios = repos
            .places()
            .studios()?
            .into_iter()
            .map(|studio| studio.id);
        // Reading takes the studio alone, also for one to the whole company.
        let of = AudienceOf::Studio;
        let own = studios.filter(|studio| may(Permission::MarketingEdit, studio, of, ask));
        let rows = repos
            .campaigns()
            .list(&own.collect::<Vec<_>>(), MOST_LISTED)?;
        Ok(Campaigns {
            items: rows.into_iter().map(info).collect(),
            can_send: ask.sends_marketing,
        })
    }
}

impl Query for CountAudience {
    type Answer = AudienceCounts;
    const FACTS: Facts = Facts {
        name: "count_audience",
        path: "/api/v1/marketing/campaigns/audience",
        title: "How many people an email would reach",
        description: "How many people fit the group of an email as it was saved, how many of them agreed to marketing email, and how many emails would go out now.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            campaign_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_campaign(&self.campaign_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AudienceCounts, Stop> {
        let row = open(&self.campaign_id, Permission::MarketingEdit, repos, ask)?;
        let (now, today) = (ask.now, earliest_today(repos, ask.now)?);
        Ok(repos.campaigns().count(&row, Moment { now, today })?)
    }
}

impl Command for CreateCampaign {
    type Done = CampaignCreated;
    const FACTS: Facts = Facts {
        name: "create_campaign",
        path: "/api/v1/marketing/campaigns/create",
        title: "Write an email to clients",
        description: "Writes an email to a group of clients. Nothing goes out before someone approves it for a time, and only people who agreed to marketing email get it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            plan_id: None,
            name: "Spring schedule".to_owned(),
            audience: Audience {
                visited_within_days: Some(180),
                ..Audience::default()
            },
            letters: example_letters(),
            pictures: Vec::new(),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let studios = repos.places().studios()?;
        let is_there = studios.iter().any(|studio| studio.id == self.studio_id);
        Ok(if is_there {
            about_audience(&self.studio_id, self.audience.of)
        } else {
            About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CampaignCreated, Stop> {
        let studios = repos.places().studios()?;
        if !studios.iter().any(|studio| studio.id == self.studio_id) {
            return Err(ProblemCode::NotFound.into());
        }
        let place = (&self.studio_id, self.audience.of);
        check_may(Permission::MarketingEdit, place, ask)?;
        check_plan(self.plan_id.as_ref(), repos)?;
        let audiences = (&self.audience, &Audience::default());
        let written = written(
            (&self.name, &self.letters),
            &self.pictures,
            audiences,
            repos,
        )?;
        let row = CampaignRow {
            id: ask.new_id()?,
            studio: self.studio_id.clone(),
            plan: self.plan_id.clone(),
            name: written.name,
            audience: self.audience.clone(),
            letters: written.letters,
            pictures: self.pictures.clone(),
            state: CampaignState::Draft,
            send_at: None,
            origin: None,
            author: ask.person()?.clone(),
            approved_by: None,
            version: 1,
        };
        repos.campaigns().add(&row, ask.now)?;
        note(&row, repos, ask)?;
        Ok(CampaignCreated {
            campaign_id: row.id,
        })
    }
}

impl Command for ChangeCampaign {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_campaign",
        path: "/api/v1/marketing/campaigns/change",
        title: "Change an email to clients",
        description: "Replaces the words of an email that has not begun to go out, and who it is for. One that was approved is a draft again.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            campaign_id: Id::example(1),
            plan_id: None,
            name: "Spring schedule".to_owned(),
            audience: Audience::default(),
            letters: example_letters(),
            pictures: Vec::new(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about_each(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        let Some(row) = repos.campaigns().get(&self.campaign_id)? else {
            return Ok(vec![About::default()]);
        };
        let now = about_audience(&row.studio, row.audience.of);
        let next = about_audience(&row.studio, self.audience.of);
        Ok(vec![now, next])
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = open(&self.campaign_id, Permission::MarketingEdit, repos, ask)?;
        let place = (&row.studio, self.audience.of);
        check_may(Permission::MarketingEdit, place, ask)?;
        if row.plan != self.plan_id {
            check_plan(self.plan_id.as_ref(), repos)?;
        }
        let audiences = (&self.audience, &row.audience);
        let written = written(
            (&self.name, &self.letters),
            &self.pictures,
            audiences,
            repos,
        )?;
        step(&mut row, CampaignStep::Edit)?;
        let row = CampaignRow {
            plan: self.plan_id.clone(),
            name: written.name,
            audience: self.audience.clone(),
            letters: written.letters,
            pictures: self.pictures.clone(),
            send_at: None,
            origin: None,
            approved_by: None,
            version: self.version,
            ..row
        };
        save(&row, repos, ask)
    }
}

/// When it goes out, if that is a time to come.
fn send_at(asked: Option<Timestamp>, now: Timestamp) -> Result<Timestamp, Refusal> {
    let Some(at) = asked else {
        return Ok(now);
    };
    let mut form = Form::default();
    form.check(
        "send_at",
        after(at, JUST_NOW) >= now && at <= after(now, A_YEAR),
    );
    form.finish()?;
    Ok(at.max(now))
}

/// Before a studio has moved here, or while it pauses, its clients hear nothing from us.
pub(super) fn check_live(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<(), Stop> {
    let merchants = repos.books().merchants()?;
    let mut own = merchants.iter().filter(|row| row.id == *merchant);
    let is_live = own.any(|row| row.state == MerchantState::Live);
    Ok(is_live.then_some(()).ok_or(ProblemCode::NotLive)?)
}

impl Command for ScheduleCampaign {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "schedule_campaign",
        path: "/api/v1/marketing/campaigns/schedule",
        title: "Approve an email to clients and send it",
        description: "Approves an email as it is, to go out at once or at a time. It goes to everyone who fits its group then and agreed to marketing email.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::SendMessages),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            campaign_id: Id::example(1),
            send_at: None,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::MarketingApprove)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_campaign(&self.campaign_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = open(&self.campaign_id, Permission::MarketingApprove, repos, ask)?;
        step(&mut row, CampaignStep::Schedule)?;
        let at = send_at(self.send_at, ask.now)?;
        if !ask.sends_marketing {
            return Err(ProblemCode::NoMarketingEmail.into());
        }
        let rules = repos.places().rules(&row.studio)?;
        let merchant = rules.ok_or(ProblemCode::NotFound)?.merchant;
        check_live(&merchant, repos)?;
        sending::ending_of(&row.studio, repos)?.ok_or(ProblemCode::NoPostalAddress)?;
        email_pictures::check_ready(&row.pictures, repos)?;
        let row = CampaignRow {
            send_at: Some(at),
            origin: Some(ask.origin.to_owned()),
            approved_by: Some(ask.person()?.clone()),
            version: self.version,
            ..row
        };
        save(&row, repos, ask)?;
        let first = sending::Batch {
            campaign: &row.id,
            at,
            number: 0,
        };
        first.plan((merchant, ask.new_id()?), repos, ask.now)?;
        Ok(Done {})
    }
}

impl Command for CancelCampaign {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "cancel_campaign",
        path: "/api/v1/marketing/campaigns/cancel",
        title: "Cancel an email to clients",
        description: "Stops an email for good. If it has begun to go out, whoever has not got it yet never will.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            campaign_id: Id::example(1),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_campaign(&self.campaign_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = open(&self.campaign_id, Permission::MarketingEdit, repos, ask)?;
        step(&mut row, CampaignStep::Cancel)?;
        row.version = self.version;
        repos.campaigns().let_go(&row.id, ask.now)?;
        save(&row, repos, ask)
    }
}
