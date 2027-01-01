//! A/B tests, from the marketer who makes one to the visitors who see it.

use futures_util::FutureExt as _;
use jiff::SignedDuration;
use openmind_contract::experiments::{
    CancelExperiment, ChangeExperiment, ChosenVersion, CreateExperiment, DecideExperiment,
    ExperimentCreated, ExperimentGoal, ExperimentInfo, ExperimentOutlook, ExperimentVerdict,
    Experiments, ForeseeExperiment, NoteGoalReached, NoteVersionSeen, PauseExperiment,
    StartExperiment, VersionChoice, VersionContent,
};
use openmind_core::experiment::ExperimentState;
use openmind_core::id::{Experiment, ExperimentVersion};
use openmind_core::split::Bps;
use openmind_ports::repos::experiments::VersionRow;
use openmind_ports::repos::{Ending, Store as _};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::cards::{no_apps, no_cards};
use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::effects::{Outside, run_due};
use crate::marketing::choosing::ChooseVersion;
use crate::marketing::experiments::ListExperiments;

/// A test of two versions with half of the visitors each. Cy is a visitor, because Cy holds no role.
struct Site {
    office: Office,
    test: Id<Experiment>,
}

fn visitor(number: u32) -> String {
    format!("visitor-number-{number:05}")
}

impl Site {
    fn new() -> Self {
        let office = Office::open();
        assert!(office.give(ANA, BO, Role::Marketer, None).is_ok());
        let made = office.act(BO, &CreateExperiment::example());
        let test = read::<ExperimentCreated>(made).experiment_id;
        Self { office, test }
    }

    fn running() -> Self {
        let site = Self::new();
        assert!(site.start().is_ok());
        site
    }

    fn info(&self) -> ExperimentInfo {
        let all: Experiments = read(self.office.look::<ListExperiments>(BO));
        let mut items = all.items.into_iter();
        items.find(|item| item.experiment_id == self.test).unwrap()
    }

    fn start(&self) -> Outcome {
        let start = StartExperiment {
            experiment_id: self.test.clone(),
            version: self.info().version,
        };
        self.office.act(ANA, &start)
    }

    fn pause(&self) -> Outcome {
        let pause = PauseExperiment {
            experiment_id: self.test.clone(),
            version: self.info().version,
        };
        self.office.act(BO, &pause)
    }

    fn cancel(&self) -> Outcome {
        let cancel = CancelExperiment {
            experiment_id: self.test.clone(),
            version: self.info().version,
        };
        self.office.act(BO, &cancel)
    }

    fn chosen(&self, by: u8, visitor: Option<String>) -> Option<ChosenVersion> {
        let query = ChooseVersion {
            slot: "home-heading".to_owned(),
            visitor,
        };
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(&query).unwrap()),
            idempotency_key: None,
        };
        read::<VersionChoice>(self.office.ask::<ChooseVersion>(by, sent)).chosen
    }

    fn shown(&self, number: u32) -> ChosenVersion {
        self.chosen(CY, Some(visitor(number))).unwrap()
    }

    fn sees(&self, by: u8, number: u32) {
        let seen = NoteVersionSeen {
            experiment_id: self.test.clone(),
            version_id: None,
            visitor: visitor(number),
        };
        assert!(self.office.act(by, &seen).is_ok());
    }

    fn clicks(&self, number: u32) {
        let goal = NoteGoalReached {
            goal: ExperimentGoal::Clicked,
            visitor: visitor(number),
        };
        assert!(self.office.act(CY, &goal).is_ok());
    }

    /// Seen and goals, over both versions.
    fn counts(&self) -> (u32, u32) {
        let versions = self.info().versions;
        let seen = versions.iter().map(|version| version.seen).sum();
        (seen, versions.iter().map(|version| version.goals).sum())
    }
}

#[test]
fn nobody_sees_a_test_before_it_starts() {
    let site = Site::new();
    assert_eq!(site.chosen(CY, Some(visitor(1))), None);
    let by_marketer = StartExperiment {
        experiment_id: site.test.clone(),
        version: 1,
    };
    let refused = code(site.office.act(BO, &by_marketer));
    assert_eq!(refused, Some(ProblemCode::NotAllowed));
    assert_eq!(site.info().verdict, None);
}

#[test]
fn a_visitor_always_sees_the_same_version_and_counts_once() {
    let site = Site::running();
    let mut names = std::collections::BTreeSet::new();
    for number in 0..12 {
        let first = site.shown(number);
        assert!(first.is_counted);
        for _ in 0..2 {
            site.sees(CY, number);
            site.clicks(number);
            assert_eq!(site.shown(number), first);
        }
        names.insert(first.name);
    }
    assert_eq!(names.len(), 2, "both versions are shown");
    assert_eq!(site.counts(), (12, 12));
}

#[test]
fn a_goal_counts_only_after_seeing_and_in_time() {
    let mut site = Site::running();
    site.clicks(1);
    assert_eq!(site.counts(), (0, 0));
    site.sees(CY, 1);
    site.sees(CY, 2);
    site.office.now = "2027-01-12T14:00:00Z".parse().unwrap();
    site.clicks(1);
    site.office.now = "2027-01-12T14:00:01Z".parse().unwrap();
    site.clicks(2);
    assert_eq!(site.counts(), (2, 1), "seven days and no second more");
}

#[test]
fn staff_and_those_without_an_id_see_what_was_there_and_are_not_counted() {
    let site = Site::running();
    for number in 0..6 {
        for shown in [
            site.chosen(BO, Some(visitor(number))),
            site.chosen(CY, None),
        ] {
            let shown = shown.unwrap();
            assert_eq!((shown.name.as_str(), shown.is_counted), ("As it is", false));
        }
        site.sees(BO, number);
    }
    assert_eq!(site.counts(), (0, 0));
}

#[test]
fn a_pause_shows_what_was_there_and_keeps_each_visitors_version() {
    let site = Site::running();
    let before: Vec<_> = (0..8).map(|number| site.shown(number)).collect();
    (0..8).for_each(|number| site.sees(CY, number));
    assert!(site.pause().is_ok());
    assert!((0..8).all(|number| site.shown(number).name == "As it is"));
    site.sees(CY, 9);
    assert_eq!(site.counts(), (8, 0));
    assert!(site.start().is_ok());
    let after: Vec<_> = (0..8).map(|number| site.shown(number)).collect();
    assert_eq!(before, after);
}

#[test]
fn the_winner_stays_until_another_test_runs_there() {
    let site = Site::running();
    let versions = site.info().versions;
    let winner = versions.iter().find(|version| !version.is_present).unwrap();
    let decide = DecideExperiment {
        experiment_id: site.test.clone(),
        winner_id: winner.version_id.clone(),
        version: site.info().version,
    };
    assert!(site.office.act(ANA, &decide).is_ok());
    let shown = (0..8).map(|number| site.shown(number));
    assert!(
        shown
            .clone()
            .all(|shown| shown.version_id == winner.version_id)
    );
    assert!(shown.clone().all(|shown| !shown.is_counted));
    assert_eq!(code(site.start()), Some(ProblemCode::WrongMoment));

    let next: ExperimentCreated = read(site.office.act(BO, &CreateExperiment::example()));
    let start = StartExperiment {
        experiment_id: next.experiment_id.clone(),
        version: 1,
    };
    assert!(site.office.act(ANA, &start).is_ok());
    assert_eq!(site.shown(1).experiment_id, next.experiment_id);
}

#[test]
fn one_part_of_the_site_has_one_test_at_a_time() {
    let site = Site::running();
    let other: ExperimentCreated = read(site.office.act(BO, &CreateExperiment::example()));
    let start = StartExperiment {
        experiment_id: other.experiment_id,
        version: 1,
    };
    let taken = [("slot".to_owned(), FieldCode::Taken)];
    assert_eq!(wrong(site.office.act(ANA, &start)), taken);
    assert!(site.pause().is_ok());
    assert_eq!(wrong(site.office.act(ANA, &start)), taken, "it may go on");
    assert!(site.cancel().is_ok());
    assert!(site.office.act(ANA, &start).is_ok());
}

#[test]
fn a_test_that_was_started_keeps_its_versions() {
    let site = Site::new();
    let change = |version| ChangeExperiment {
        experiment_id: site.test.clone(),
        name: "Another name".into(),
        version,
        ..ChangeExperiment::example()
    };
    assert!(site.office.act(BO, &change(1)).is_ok());
    assert_eq!(site.info().name, "Another name");
    assert_eq!(site.info().versions.len(), 2);
    assert!(site.start().is_ok());
    let late = site.office.act(BO, &change(site.info().version));
    assert_eq!(code(late), Some(ProblemCode::WrongMoment));
}

/// How long it will take, by what is known of the part. `None` for what is left out.
fn foreseen(site: &Site, visitors: Option<u32>, rate_bps: Option<u16>) -> ExperimentOutlook {
    let query = ForeseeExperiment {
        visitors_a_week: visitors,
        rate_bps,
        ..ForeseeExperiment::example()
    };
    let sent = Sent {
        input: Input::Pairs(&serde_urlencoded::to_string(&query).unwrap()),
        idempotency_key: None,
    };
    read(site.office.ask::<ForeseeExperiment>(BO, sent))
}

#[test]
fn how_long_a_test_takes_needs_the_visitors_and_their_rate() {
    let site = Site::running();
    assert_eq!(foreseen(&site, None, None).days, None, "nothing is known");
    assert!(!foreseen(&site, None, None).is_worth_it);
    let said = foreseen(&site, Some(1_000), Some(1_000));
    assert_eq!((said.days, said.is_worth_it), (Some(51), true));
    let few = foreseen(&site, Some(200), Some(1_000));
    assert_eq!((few.days, few.is_worth_it), (Some(252), false));
}

/// Twenty new visitors on each of so many days. All click on what is there, and half on the new
/// words.
fn busy(site: &mut Site, from: Timestamp, days: u32) {
    let mut number = u32::try_from(from.as_second() / 3_600 % 100_000).unwrap();
    for day in 0..days {
        let since = SignedDuration::from_hours(i64::from(day).saturating_mul(24));
        site.office.now = from.checked_add(since).unwrap();
        for _ in 0..20 {
            number = number.saturating_add(1);
            site.sees(CY, number);
            if number % 2 == 0 || site.shown(number).name == "As it is" {
                site.clicks(number);
            }
        }
    }
}

#[test]
fn an_earlier_test_knows_the_visitors_of_a_week_without_its_pauses() {
    let mut site = Site::running();
    let start = site.office.now;
    busy(&mut site, start, 6);
    assert!(!foreseen(&site, None, None).is_from_earlier, "no week yet");
    assert!(site.pause().is_ok());
    site.office.now = "2027-03-01T14:00:00Z".parse().unwrap();
    assert!(site.start().is_ok());
    let later = site.office.now;
    busy(&mut site, later, 1);
    let known = foreseen(&site, None, None);
    assert_eq!(known.visitors_a_week, Some(140));
    assert!(known.is_from_earlier);
    assert_eq!(known.rate_bps, None, "fewer than 100 saw what is there");
    let said = foreseen(&site, Some(700), Some(500));
    assert_eq!(said.visitors_a_week, Some(700));
    assert!(!said.is_from_earlier);
}

#[test]
fn todays_rate_is_that_of_the_version_that_is_shown_now() {
    let mut site = Site::running();
    let start = site.office.now;
    busy(&mut site, start, 15);
    assert_eq!(foreseen(&site, None, None).rate_bps, Some(10_000));
    let info = site.info();
    let new = info.versions.iter().find(|version| !version.is_present);
    let decide = DecideExperiment {
        experiment_id: site.test.clone(),
        winner_id: new.unwrap().version_id.clone(),
        version: info.version,
    };
    assert!(site.office.act(ANA, &decide).is_ok());
    let rate = foreseen(&site, None, None).rate_bps.unwrap();
    assert!((3_500..6_500).contains(&rate), "about half: {rate}");
}

/// Two of forty click on what is there, and three on the new words.
fn leaning(moves: bool) -> Site {
    let mut site = Site::new();
    let change = ChangeExperiment {
        experiment_id: site.test.clone(),
        moves,
        ..ChangeExperiment::example()
    };
    assert!(site.office.act(BO, &change).is_ok());
    assert!(site.start().is_ok());
    let mut seen = [0_u32; 2];
    for number in 0..260 {
        let is_new = site.shown(number).name != "As it is";
        site.sees(CY, number);
        let own = seen.get_mut(usize::from(is_new)).unwrap();
        *own = own.saturating_add(1);
        if *own % 40 < if is_new { 3 } else { 2 } {
            site.clicks(number);
        }
    }
    site.office.now = "2027-01-20T14:00:00Z".parse().unwrap();
    site
}

fn shares(site: &Site) -> Vec<u16> {
    let versions = site.info().versions.into_iter();
    versions.map(|version| version.share_bps).collect()
}

#[test]
fn shares_move_to_the_better_version_only_where_someone_asked_for_it() {
    for (moves, does_move) in [(false, false), (true, true)] {
        let site = leaning(moves);
        assert_eq!(site.info().moves, moves);
        let before = site.info();
        assert!(matches!(
            before.verdict,
            Some(ExperimentVerdict::Leaning { .. })
        ));
        site.office.run_jobs();
        let [present, new] = shares(&site)[..] else {
            panic!("two versions");
        };
        assert_eq!(new > 7_000, does_move, "{present} {new}");
        assert_eq!(present + new, 10_000);
        assert!(present >= 1_000);
        let after = site.info();
        assert_eq!(
            after.version, before.version,
            "an open form can still be sent"
        );
        assert_eq!(after.verdict, before.verdict);
    }
}

/// A page that stood open while the shares moved says what it had shown.
#[test]
fn a_visitor_is_counted_for_the_version_that_was_shown() {
    let site = leaning(true);
    let all = || 1_000..1_100;
    let before: Vec<_> = all().map(|number| site.shown(number)).collect();
    site.office.run_jobs();
    let now: Vec<_> = all().map(|number| site.shown(number)).collect();
    assert_ne!(now, before, "some would see the other one");
    for (number, shown) in all().zip(&before) {
        let seen = NoteVersionSeen {
            experiment_id: site.test.clone(),
            version_id: Some(shown.version_id.clone()),
            visitor: visitor(number),
        };
        assert!(site.office.act(CY, &seen).is_ok());
    }
    let after: Vec<_> = all().map(|number| site.shown(number)).collect();
    assert_eq!(after, before);
}

#[test]
fn a_version_of_another_test_counts_as_none() {
    let site = Site::running();
    let drawn = site.shown(1);
    let seen = NoteVersionSeen {
        experiment_id: site.test.clone(),
        version_id: Some(Id::example(9)),
        visitor: visitor(1),
    };
    assert!(site.office.act(CY, &seen).is_ok());
    assert_eq!(site.shown(1), drawn);
    assert_eq!(site.counts(), (1, 0));
}

/// Three versions with a fifth of the visitors each.
fn three_versions() -> ChangeExperiment {
    let mut change = ChangeExperiment {
        moves: true,
        ..ChangeExperiment::example()
    };
    let mut third = change.versions.last().cloned().unwrap();
    third.name = "Breathe".into();
    change.versions.push(third);
    for version in &mut change.versions {
        version.share_bps = 2_000;
    }
    change
}

#[test]
fn a_clear_winner_gets_all_but_the_least_and_nobody_new_comes_into_the_test() {
    let mut site = Site::new();
    let change = ChangeExperiment {
        experiment_id: site.test.clone(),
        ..three_versions()
    };
    assert!(site.office.act(BO, &change).is_ok());
    assert!(site.start().is_ok());
    for number in 0..700 {
        site.sees(CY, number);
        if site.shown(number).name == "Breathe" {
            site.clicks(number);
        }
    }
    let inside = |site: &Site| -> Vec<bool> {
        let all = 1_000..1_100;
        all.map(|number| site.shown(number).is_counted).collect()
    };
    let before = inside(&site);
    site.office.now = "2027-01-20T14:00:00Z".parse().unwrap();
    site.office.run_jobs();
    assert_eq!(shares(&site), [1_000, 1_000, 4_000]);
    assert_eq!(inside(&site), before);
}

#[test]
fn shares_stay_in_a_pause_and_before_the_counts_say_anything() {
    let mut site = leaning(true);
    site.office.now = "2027-01-10T14:00:00Z".parse().unwrap();
    site.office.run_jobs();
    assert_eq!(shares(&site), [5_000, 5_000], "too early");
    site.office.now = "2027-01-20T14:00:00Z".parse().unwrap();
    assert!(site.pause().is_ok());
    site.office.run_jobs();
    assert_eq!(shares(&site), [5_000, 5_000]);
}

/// Ids made at one moment are in no order, so these run backwards.
#[test]
fn versions_stay_in_the_order_they_were_written_in() {
    let site = Site::new();
    let names = ["As it is", "Tea", "Sea", "Bay"];
    let id = |number| Id::<ExperimentVersion>::example(number);
    let ids = [id(4), id(3), id(2), id(1)];
    let kept = site.office.studio.store.change(&mut |repos| {
        let versions: Vec<_> = names
            .into_iter()
            .zip(ids.clone())
            .map(|(name, id)| VersionRow {
                id,
                name: name.to_owned(),
                is_present: name == "As it is",
                share: Bps::new(2_500).unwrap(),
                content: VersionContent::default(),
                seen: 0,
                goals: 0,
            })
            .collect();
        repos.experiments().set_versions(&site.test, &versions)?;
        Ok(Ending::Keep)
    });
    assert!(kept.is_ok());
    let found: Vec<_> = site
        .info()
        .versions
        .into_iter()
        .map(|one| one.name)
        .collect();
    assert_eq!(found, names);
}

#[test]
fn versions_that_make_no_test_are_refused() {
    let office = Office::open();
    let good = CreateExperiment::example();
    let mut shares_over_whole = good.clone();
    let mut no_present = good.clone();
    let mut one_share_over_whole = good.clone();
    for draft in &mut shares_over_whole.versions {
        draft.share_bps = 6_000;
    }
    for draft in &mut no_present.versions {
        draft.is_present = false;
    }
    one_share_over_whole.versions.last_mut().unwrap().share_bps = 10_001;
    let alone = CreateExperiment {
        versions: good.versions.first().cloned().into_iter().collect(),
        ..good
    };
    for test in [shares_over_whole, no_present, one_share_over_whole, alone] {
        let refused = wrong(office.act(ANA, &test));
        assert_eq!(refused, [("versions".to_owned(), FieldCode::WrongForm)]);
    }
}

#[test]
fn the_counts_say_who_is_ahead_and_the_marks_go_after_a_month() {
    let mut site = Site::running();
    let first_seen = |site: &Site| {
        let mut present = 0;
        for number in 0..260 {
            site.sees(CY, number);
            let shown = site.shown(number);
            present += u32::from(shown.name == "As it is");
            // One in ten clicks on the old version, and half on the new one.
            let every = if shown.name == "As it is" { 10 } else { 2 };
            if number % every == 0 {
                site.clicks(number);
            }
        }
        present
    };
    let present = first_seen(&site);
    assert!((100..=160).contains(&present), "about half: {present}");
    assert!(matches!(
        site.info().verdict,
        Some(ExperimentVerdict::TooEarly {
            more_days_needed: 14,
            ..
        })
    ));
    site.office.now = "2027-01-20T14:00:00Z".parse().unwrap();
    let info = site.info();
    let new = info.versions.iter().find(|version| !version.is_present);
    let Some(ExperimentVerdict::Winner { chance }) = info.verdict else {
        panic!("{:?}", info.verdict);
    };
    assert_eq!(chance.version_id, new.unwrap().version_id);

    assert!(site.cancel().is_ok());
    let marks = "SELECT count(*) AS n FROM experiment_units";
    let counts = site.counts();
    for (now, left) in [("2027-02-19T13:59:59Z", 260), ("2027-02-19T14:00:01Z", 0)] {
        let outside = Outside {
            store: &site.office.studio.store,
            clock: &SetClock::at(now.parse().unwrap()),
            pause: &SetClock::at(now.parse().unwrap()),
            secrets: &site.office.studio.secrets,
            ids: &site.office.studio.ids,
            messages: &Mailbox::default(),
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            entropy: &CountedBytes::default(),
            websites: &SomeWebsites::default(),
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        run_due(outside).now_or_never().unwrap().unwrap();
        assert_eq!(site.office.studio.count(marks), left);
    }
    assert_eq!(site.counts(), counts, "the daily counts stay");
    assert_eq!(site.info().state, ExperimentState::Cancelled);
}

#[test]
fn an_id_that_could_be_a_name_or_an_address_is_refused() {
    let site = Site::running();
    for visitor in ["ana@example.com", "short", &"x".repeat(65)] {
        let seen = NoteVersionSeen {
            experiment_id: site.test.clone(),
            version_id: None,
            visitor: visitor.to_owned(),
        };
        let refused = wrong(site.office.act(CY, &seen));
        assert_eq!(refused, [("visitor".to_owned(), FieldCode::WrongForm)]);
    }
}
