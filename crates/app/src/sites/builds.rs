//! Starts the build of a website whose pages are made ahead, when something changed that they show.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_contract::sites::{BuildState, SetSiteBuild, SiteBuildInfo};
use openmind_contract::snapshot::{GetSnapshot, Snapshot};
use openmind_core::access::Need;
use openmind_core::id::{Id, Site};
use openmind_core::keys::{Purpose, RootKey, hex};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::site::CalledAddress;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{APP_LANE, Effect, NewEffect};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::sites::SiteBuildRow;
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{Step, Written};
use openmind_ports::websites::unusable;
use sha2::{Digest, Sha256};

use super::{changed, edits, find};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::effects::Outside;
use crate::jobs::fault;

/// A build takes some minutes, and changes seldom come alone.
const BETWEEN: SignedDuration = SignedDuration::from_mins(10);
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// Then the next change starts it, or a person. A host that is only slow may have begun with each try,
/// so there are few of them.
const TRIED_FOR: SignedDuration = SignedDuration::from_mins(5);

impl Command for SetSiteBuild {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_site_build",
        path: "/api/v1/sites/build/set",
        title: "Start the build of a website",
        description: "For a website whose pages are built ahead. From now on we call this address when something changed that the pages show, such as a price or a class, every 10 minutes at most, and once a day, because the days it shows move on. It is also called right away.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            site_id: Id::example(1),
            address: Some(Token(Secret::new(
                "https://api.example.com/deploy-hooks/a1b2c3".to_owned(),
            ))),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let site = find(&self.site_id, repos)?.id;
        let Some(typed) = &self.address else {
            repos.sites().stop_build(&site)?;
            return changed(site, repos, ask);
        };
        let wrong = |_| Refusal::fields(&[("address", FieldCode::WrongForm)]);
        let address: CalledAddress = typed.0.reveal().parse().map_err(wrong)?;
        let plain = Secret::new(address.as_str().to_owned());
        let root = &ask.secrets.root;
        let sealed = root
            .seal(Purpose::SiteBuild, site.as_str(), &plain, ask.random())
            .map_err(|_| ProblemCode::Unavailable)?;
        repos.sites().keep_build(&SiteBuildRow {
            site: site.clone(),
            host: address.host().to_owned(),
            address_sealed: sealed,
            seen: None,
            asked_at: None,
            went_well: None,
        })?;
        repos.jobs().hurry(JobName::WatchForSites, ask.now)?;
        changed(site, repos, ask)
    }
}

pub fn told(build: SiteBuildRow) -> SiteBuildInfo {
    SiteBuildInfo {
        host: build.host,
        state: match build.went_well {
            None => BuildState::Waiting,
            Some(true) => BuildState::Started,
            Some(false) => BuildState::Failed,
        },
        at: build.asked_at,
    }
}

/// Of what the pages of a website show. How many places are left is not among it, because that is
/// asked for when a page is opened.
fn mark(repos: &dyn Repos, ask: &Ask<'_>) -> Result<String, Stop> {
    let Snapshot {
        facts,
        mut schedules,
        schema_org,
    } = GetSnapshot { language: None }.run(repos, ask)?;
    for schedule in &mut schedules {
        for session in &mut schedule.sessions {
            (session.places_left, session.online_places_left) = (0, 0);
        }
        for course in &mut schedule.courses {
            course.places_left = 0;
        }
    }
    let shown = serde_json::to_vec(&(facts, schedules, schema_org));
    let shown = shown.map_err(|_| DbFault::TooLarge)?;
    Ok(hex(&Sha256::digest(shown)))
}

/// Plans the build of each website that shows something else by now.
pub fn watch(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let builds = repos.sites().builds()?;
    if builds.is_empty() {
        return Ok(after(ask.now, DAY));
    }
    let now = mark(repos, ask).map_err(fault)?;
    for build in builds {
        if build.seen.as_deref() == Some(now.as_str()) {
            continue;
        }
        let site = build.site.clone();
        let lane = format!("{APP_LANE}{site}");
        if repos.effects().is_busy(&lane)? {
            // Not seen yet, so the next look finds it again.
            continue;
        }
        repos.effects().add(
            &NewEffect {
                id: ask.new_id()?,
                once_key: format!("rebuild:{site}:{}", ask.now.as_millisecond()),
                lane,
                effect: Effect::RebuildSite(site),
                merchant: None,
                run_after: ask.now,
                give_up_at: after(ask.now, TRIED_FOR),
            },
            ask.now,
        )?;
        repos.sites().keep_build(&SiteBuildRow {
            seen: Some(now.clone()),
            asked_at: Some(ask.now),
            went_well: None,
            ..build
        })?;
    }
    Ok(after(ask.now, BETWEEN))
}

const OPEN: Step = Step("websites.open");

fn open(build: &SiteBuildRow, root: &RootKey) -> Option<CalledAddress> {
    let opened = root.open(
        Purpose::SiteBuild,
        build.site.as_str(),
        &build.address_sealed,
    );
    opened.ok()?.reveal().parse().ok()
}

fn of(site: &Id<Site>, repos: &dyn Repos) -> Result<Option<SiteBuildRow>, DbFault> {
    let mut builds = repos.sites().builds()?.into_iter();
    Ok(builds.find(|build| build.site == *site))
}

/// Carries out [`Effect::RebuildSite`]. `None`: nobody wants it any more.
pub async fn start(outside: Outside<'_>, site: &Id<Site>) -> Result<Option<Written<()>>, DbFault> {
    let mut build = None;
    outside.store.look(&mut |repos| {
        build = of(site, repos)?;
        Ok(())
    })?;
    let Some(build) = build else {
        return Ok(None);
    };
    let went = match open(&build, &outside.secrets.root) {
        Some(address) => outside.websites.start_build(&address).await,
        // Such as after a backup was brought back under another root key. A person sets it again.
        None => Written::Not(unusable(OPEN)),
    };
    let went_well = Some(went == Written::Done(()));
    outside.store.change(&mut |repos| {
        // Another address may stand there by now.
        let still = of(site, repos)?.filter(|now| now.address_sealed == build.address_sealed);
        if let Some(now) = still {
            repos
                .sites()
                .keep_build(&SiteBuildRow { went_well, ..now })?;
        }
        Ok(Ending::Keep)
    })?;
    Ok(Some(went))
}
