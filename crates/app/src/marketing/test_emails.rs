//! Sends a test of an email to the person who asked for it, and to nobody else.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::auto_emails::TestAutoEmail;
use openmind_contract::campaigns::{TestCampaign, TestOnItsWay};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission};
use openmind_core::auto_email::{Occasion, days_from, page_token};
use openmind_core::consent::Agreed;
use openmind_core::id::{AutoEmail, Campaign, EffectRow, Id, Kind, MediaItem, Person, Studio};
use openmind_core::keys::RootKey;
use openmind_core::locale::Locale;
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::{ClaimedEffect, Effect, EffectResult, NewEffect, TestedEmail};
use openmind_ports::messages::MarketingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::auto_emails::AutoEmailRow;
use openmind_ports::service::IdempotencyKey;

use super::auto_sending::{LETTER_PAGE, PAUSE_PAGE, others};
use super::email_pictures;
use super::sending::{STOP_AT_ONCE, STOP_PAGE, ending_of, work};
use super::writing::{self, AutoFacts, CampaignFacts, PassValues};
use super::{about_campaign, about_studio, auto_emails, campaigns, makes};
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::effects::{Outside, for_whom, result};
use crate::form::too_many;
use crate::sign_in::may_sign_in;

/// A test is a moment's thing. After that, whoever asked has seen it.
const GIVE_UP_AFTER: SignedDuration = SignedDuration::from_mins(10);
/// One at a time for each person, so nobody fills their mailbox by pressing twice.
const ONE_AT_A_TIME: SignedDuration = SignedDuration::from_mins(1);
/// What a pass shows in a test.
const TEST_VISITS_LEFT: u32 = 3;

/// What a caller wants tested, once the email was found for them.
#[derive(Debug)]
struct Want<'a> {
    email: TestedEmail,
    studio: &'a Id<Studio>,
    pictures: &'a [Id<MediaItem>],
    language: &'a str,
    has_language: bool,
    lacks_link: bool,
}

/// The person and place that a test is written for.
#[derive(Debug)]
struct Stamp<'a> {
    origin: &'a str,
    language: &'a str,
    given: &'a str,
    token: &'a str,
    effect: &'a Id<EffectRow>,
    now: Timestamp,
}

impl Command for TestCampaign {
    type Done = TestOnItsWay;
    const FACTS: Facts = Facts {
        name: "test_campaign",
        path: "/api/v1/marketing/campaigns/test",
        title: "Send yourself a test of an email to clients",
        description: "Sends a copy of an email to clients, as it was saved, to the address of the person who asks, and to nobody else.",
        from: CalledFrom::OwnPages,
        // A program has no use for it: it would fill the mailbox of the person it works for.
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            campaign_id: Id::example(1),
            language: "en".into(),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_campaign(&self.campaign_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TestOnItsWay, Stop> {
        let row = campaigns::open(&self.campaign_id, Permission::MarketingEdit, repos, ask)?;
        let want = Want {
            email: TestedEmail::Campaign(row.id.clone()),
            studio: &row.studio,
            pictures: &row.pictures,
            language: self.language.as_typed(),
            has_language: row.letters.contains_key(self.language.as_typed()),
            lacks_link: false,
        };
        wants_test(want, repos, ask)
    }
}

impl Command for TestAutoEmail {
    type Done = TestOnItsWay;
    const FACTS: Facts = Facts {
        name: "test_auto_email",
        path: "/api/v1/marketing/auto-emails/test",
        title: "Send yourself a test of an email that sends itself",
        description: "Sends a copy of an email that sends itself, as it is now, to the address of the person who asks, and to nobody else.",
        from: CalledFrom::OwnPages,
        // A program has no use for it: it would fill the mailbox of the person it works for.
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            occasion: Occasion::FirstVisit,
            language: "en".into(),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_studio(&self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TestOnItsWay, Stop> {
        auto_emails::open(&self.studio_id, Permission::MarketingEdit, repos, ask)?;
        let rows = repos.auto_emails().settings()?;
        let row = auto_emails::setting((&self.studio_id, self.occasion), &rows, repos)?;
        let want = Want {
            email: TestedEmail::Auto {
                studio: self.studio_id.clone(),
                occasion: self.occasion,
            },
            studio: &row.studio,
            pictures: &row.pictures,
            language: self.language.as_typed(),
            has_language: row.letters.contains_key(self.language.as_typed()),
            lacks_link: row.occasion == Occasion::Review && row.link.is_none(),
        };
        wants_test(want, repos, ask)
    }
}

fn wants_test(want: Want<'_>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TestOnItsWay, Stop> {
    if !ask.sends_marketing {
        return Err(ProblemCode::NoMarketingEmail.into());
    }
    ending_of(want.studio, repos)?.ok_or(ProblemCode::NoPostalAddress)?;
    email_pictures::check_ready(want.pictures, repos)?;
    if want.lacks_link {
        return Err(Refusal::wrong("link").into());
    }
    if !want.has_language {
        return Err(Refusal::wrong("language").into());
    }
    let person = ask.person()?;
    let mailbox = repos
        .people()
        .mailbox(person)?
        .ok_or(ProblemCode::NotFound)?;
    let lane = lane(person);
    if repos.effects().is_busy(&lane)? {
        return Err(too_many(ONE_AT_A_TIME));
    }
    let id = ask.new_id()?;
    let once_key = format!("test_email:{id}");
    let effect = NewEffect {
        id,
        once_key,
        lane,
        effect: Effect::SendTestEmail {
            person: person.clone(),
            email: want.email,
            language: want.language.to_owned(),
            origin: ask.origin.to_owned(),
        },
        merchant: None,
        run_after: ask.now,
        give_up_at: after(ask.now, GIVE_UP_AFTER),
    };
    repos.effects().add(&effect, ask.now)?;
    let comes_back = repos.consents().comes_back(person)?.is_some();
    Ok(TestOnItsWay {
        address: mailbox.email.as_str().to_owned(),
        comes_back,
    })
}

fn lane(person: &Id<Person>) -> String {
    format!("test_email:{person}")
}

/// Sends the test to whoever asked for it, if everything it needs is still there.
pub(crate) async fn send(
    outside: Outside<'_>,
    claimed: &ClaimedEffect,
) -> Result<EffectResult, DbFault> {
    if claimed.give_up_at <= outside.clock.now() {
        return Ok(EffectResult::Dropped);
    }
    let built = work(outside, |work| {
        let claimed = for_whom(claimed, work.repos)?;
        letter_for(&claimed, (work.repos, work.now), outside)
    })?;
    let Some(message) = built.flatten() else {
        return Ok(EffectResult::Dropped);
    };
    let written = outside.messages.send_marketing(&message).await;
    Ok(result(written, outside.clock.now(), claimed.attempt))
}

fn letter_for(
    claimed: &ClaimedEffect,
    (repos, now): (&dyn Repos, Timestamp),
    outside: Outside<'_>,
) -> Result<Option<MarketingMessage>, DbFault> {
    let Effect::SendTestEmail {
        person,
        email,
        language,
        origin,
    } = &claimed.effect
    else {
        return Ok(None);
    };
    // After a restore it may have waited long enough for them to be kept out.
    if !may_sign_in(person, repos)? {
        return Ok(None);
    }
    let mailbox = repos.people().mailbox(person)?;
    let name = repos.people().name(person)?;
    let Some((mailbox, name)) = mailbox.zip(name) else {
        return Ok(None);
    };
    let agreed = Agreed::for_a_test(person.clone());
    let token = agreed.stop_token(&outside.secrets.root);
    let stamp = Stamp {
        origin,
        language,
        given: &name.given,
        token: &token,
        effect: &claimed.id,
        now,
    };
    let written = match email {
        TestedEmail::Campaign(campaign) => campaign_message(campaign, &stamp, repos, outside)?,
        TestedEmail::Auto { studio, occasion } => {
            auto_message((studio, *occasion), &stamp, repos, outside)?
        }
    };
    Ok(written.map(|written| MarketingMessage {
        to: mailbox.email,
        subject: written.subject,
        text: written.text,
        html: written.html,
        stop_at: format!("{}{STOP_AT_ONCE}{token}", stamp.origin),
        once: IdempotencyKey(claimed.id.to_string()),
        agreed,
    }))
}

fn campaign_message(
    campaign: &Id<Campaign>,
    stamp: &Stamp<'_>,
    repos: &dyn Repos,
    outside: Outside<'_>,
) -> Result<Option<writing::Written>, DbFault> {
    let Some(row) = repos.campaigns().get(campaign)? else {
        return Ok(None);
    };
    let Some(letter) = row.letters.get(stamp.language) else {
        return Ok(None);
    };
    let language = language(stamp.language)?;
    let Some(ending) = ending_of(&row.studio, repos)? else {
        return Ok(None);
    };
    let root = &outside.secrets.root;
    let pictures = email_pictures::shown(&row.pictures, repos, (stamp.origin, root))?;
    let stop = format!("{}{STOP_PAGE}{}", stamp.origin, stamp.token);
    Ok(Some(writing::campaign(CampaignFacts {
        letter,
        language: &language,
        given: stamp.given,
        ending: &ending,
        stop: &stop,
        pictures: &pictures,
        is_test: true,
    })))
}

fn auto_message(
    (studio, occasion): (&Id<Studio>, Occasion),
    stamp: &Stamp<'_>,
    repos: &dyn Repos,
    outside: Outside<'_>,
) -> Result<Option<writing::Written>, DbFault> {
    let Some(row) = setting_of(studio, occasion, repos)? else {
        return Ok(None);
    };
    let Some(letter) = row.letters.get(stamp.language) else {
        return Ok(None);
    };
    let language = language(stamp.language)?;
    let Some(ending) = ending_of(studio, repos)? else {
        return Ok(None);
    };
    let Some(zone) = studio_zone(studio, repos)? else {
        return Ok(None);
    };
    let root = &outside.secrets.root;
    let page = fresh_page(stamp.origin, stamp.effect, root)?;
    let others = others(&row, &language, repos)?;
    let pictures = email_pictures::shown(&row.pictures, repos, (stamp.origin, root))?;
    let pass = occasion.is_of_a_pass().then(|| PassValues {
        visits_left: Some(TEST_VISITS_LEFT),
        ends_on: days_from(zone.day(stamp.now), i32::from(row.number)),
    });
    let stop = format!("{}{STOP_PAGE}{}", stamp.origin, stamp.token);
    let pause = format!("{}{PAUSE_PAGE}{}", stamp.origin, stamp.token);
    Ok(Some(writing::automatic(AutoFacts {
        letter,
        language: &language,
        given: stamp.given,
        ending: &ending,
        stop: &stop,
        pause: &pause,
        pictures: &pictures,
        pass: pass.as_ref(),
        offer: row.offer.as_ref(),
        occasion,
        link: row.link.as_deref(),
        origin: stamp.origin,
        page: &page,
        others: &others,
        is_test: true,
    })))
}

fn setting_of(
    studio: &Id<Studio>,
    occasion: Occasion,
    repos: &dyn Repos,
) -> Result<Option<AutoEmailRow>, DbFault> {
    let rows = repos.auto_emails().settings()?;
    match auto_emails::setting((studio, occasion), &rows, repos) {
        Ok(row) => Ok(Some(row)),
        Err(Stop::Db(fault)) => Err(fault),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(None),
    }
}

fn studio_zone(studio: &Id<Studio>, repos: &dyn Repos) -> Result<Option<Zone>, DbFault> {
    let studios = repos.places().studios()?;
    let mut own = studios.into_iter().filter(|row| row.id == *studio);
    Ok(own.next().map(|row| row.time_zone))
}

/// A link that belongs to no email, so the page behind it finds nothing.
fn fresh_page(origin: &str, effect: &Id<EffectRow>, root: &RootKey) -> Result<String, DbFault> {
    let id = page_id(effect)?;
    let token = page_token(root, &id);
    Ok(format!("{origin}{LETTER_PAGE}{token}"))
}

/// The same for each try, so a lost answer is asked for with the same words.
fn page_id(effect: &Id<EffectRow>) -> Result<Id<AutoEmail>, DbFault> {
    let column = "id";
    let body = effect
        .as_str()
        .strip_prefix(EffectRow::PREFIX)
        .and_then(|rest| rest.strip_prefix('_'))
        .ok_or(DbFault::Corrupt { column })?;
    let text = format!("{}_{body}", AutoEmail::PREFIX);
    text.parse().map_err(|_| DbFault::Corrupt { column })
}

fn language(text: &str) -> Result<Locale, DbFault> {
    text.parse().map_err(|_| DbFault::Corrupt {
        column: "letters_json",
    })
}
