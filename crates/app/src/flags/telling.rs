//! When a test moves a release back, or lets it stand still, those who answer for the flag are told
//! by email.

use std::collections::BTreeSet;

use jiff::SignedDuration;
use openmind_contract::flag_tests::{FlagTestState, WhenWorse, WhyEnded};
use openmind_core::access::{Actor, Strength};
use openmind_core::flag::Serve;
use openmind_core::id::{FlagTest, Id, Person};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::Repos;
use openmind_ports::repos::flag_tests::FlagTestRow;
use openmind_ports::repos::people::Mailbox;

use super::makes;
use super::watching::serve_at;
use crate::action::{Ask, Stop};
use crate::words::{self, Letter};

/// By then they have seen it themselves.
const HELPS_FOR: SignedDuration = SignedDuration::from_hours(24 * 2);
/// How far back the last person is looked for who changed the setting.
const LOOKED_BACK: u32 = 20;

/// What a test did by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlagNews {
    /// A metric got worse, so everyone has the old variation again.
    WentBack { metric: String },
    /// A metric got worse, so the change stands still.
    HeldForWorse { metric: String },
    /// Something counts wrong, so the change stands still.
    HeldForShares,
    /// Too few visitors came until now, so the change stands still and the test goes on.
    HeldForVisitors,
    /// Everyone has the new variation before enough visitors came.
    TooFew,
}

/// The keeper of the flag, and whoever changed its setting last.
fn answers_for(test: &FlagTestRow, repos: &dyn Repos) -> Result<BTreeSet<Id<Person>>, DbFault> {
    let flags = repos.flags();
    let keeper = flags.flag(&test.flag)?.and_then(|flag| flag.keeper);
    let changes = flags.history(&test.flag, test.environment, None, LOOKED_BACK)?;
    let last = changes.into_iter().find_map(|change| change.changed_by);
    Ok(keeper.into_iter().chain(last).collect())
}

/// Wishes an email for each of them. What it says is read when it goes out.
pub fn plan(test: &FlagTestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    for person in answers_for(test, repos)? {
        let test = &test.id;
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("tell_of_flag:{test}:{person}:{}", ask.now.as_millisecond()),
            lane: format!("person:{person}"),
            effect: Effect::TellOfFlag {
                test: test.clone(),
                person,
            },
            merchant: None,
            run_after: ask.now,
            give_up_at: after(ask.now, HELPS_FOR),
        };
        repos.effects().add(&effect, ask.now)?;
    }
    Ok(())
}

/// `None` if a person has changed it since then.
fn news(test: &FlagTestRow, repos: &dyn Repos) -> Result<Option<FlagNews>, DbFault> {
    if test.state == FlagTestState::Running {
        let mut rows = repos.flags().settings(Some(test.environment))?.into_iter();
        let row = rows.find(|row| row.flag == test.flag);
        let serve = row
            .as_ref()
            .and_then(|row| serve_at(&row.setting, test.rule.as_deref()));
        let stands = matches!(serve, Some(Serve::Gradual(gradual)) if gradual.held_at.is_some());
        return Ok(stands.then_some(FlagNews::HeldForVisitors));
    }
    Ok(match test.why_ended {
        Some(WhyEnded::GotWorse) => {
            let metric = metric_name(test, repos)?;
            Some(match test.plan.when_worse {
                Some(WhenWorse::Hold) => FlagNews::HeldForWorse { metric },
                Some(WhenWorse::GoBack) | None => FlagNews::WentBack { metric },
            })
        }
        Some(WhyEnded::SharesWrong) => Some(FlagNews::HeldForShares),
        Some(WhyEnded::TooFew) => Some(FlagNews::TooFew),
        Some(WhyEnded::Stopped | WhyEnded::FlagChanged | WhyEnded::Finished) | None => None,
    })
}

fn metric_name(test: &FlagTestRow, repos: &dyn Repos) -> Result<String, DbFault> {
    let key = test.worse_metric.clone().unwrap_or_default();
    let mut metrics = repos.flag_tests().metrics()?.into_iter();
    let found = metrics.find(|metric| metric.key == key);
    Ok(found.map_or(key, |metric| metric.name))
}

/// `None` as well for someone who no longer does marketing here.
pub fn letter(
    repos: &dyn Repos,
    test: &Id<FlagTest>,
    person: &Id<Person>,
) -> Result<Option<(Mailbox, Letter)>, DbFault> {
    let (Some(test), Some(company)) = (repos.flag_tests().test(test)?, repos.company().get()?)
    else {
        return Ok(None);
    };
    let who = Actor::Person {
        id: person.clone(),
        roles: repos.people().roles(person)?,
        held_back: Vec::new(),
        strength: Strength::Usual,
    };
    let flag = repos.flags().flag(&test.flag)?;
    let mailbox = repos.people().mailbox(person)?;
    let (Ok(()), Some(flag), Some(mailbox)) = (who.meets(&makes()), flag, mailbox) else {
        return Ok(None);
    };
    let language = mailbox.language.as_ref().unwrap_or(&company.default_locale);
    let news = news(&test, repos)?;
    let letter = news.map(|news| {
        let names = (flag.name.as_str(), test.plan.name.as_typed());
        words::news_of_flag(language, names, test.environment, &news)
    });
    Ok(letter.map(|letter| (mailbox, letter)))
}
