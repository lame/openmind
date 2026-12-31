use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use futures_util::FutureExt;
use openmind_core::offline::{OfflineKey, Zeroizing};

use super::*;
use crate::fake::{Platform, counted};

const NOW: Timestamp = Timestamp::UNIX_EPOCH;

struct Book {
    kept: RefCell<(Instance, Operation)>,
    /// Loses this one, as when we crash before it is saved.
    loses: Cell<Option<u32>>,
    saves: Cell<u32>,
    sealed: RefCell<Vec<(SealedKey, Timestamp)>>,
    seen_at: RefCell<BTreeMap<String, Timestamp>>,
    clock: Rc<Cell<Timestamp>>,
    refuses_sealed: Cell<bool>,
}

#[async_trait(?Send)]
impl Desk for Book {
    async fn keep(&self, instance: &Instance, operation: &Operation) -> Result<(), NotSaved> {
        let number = counted(&self.saves);
        if self.loses.get() == Some(number) {
            return Err(NotSaved);
        }
        self.kept.replace((instance.clone(), operation.clone()));
        Ok(())
    }

    async fn keep_sealed(&self, copy: &SealedKey) -> Result<(), NotSaved> {
        if self.refuses_sealed.get() {
            return Err(NotSaved);
        }
        self.sealed
            .borrow_mut()
            .push((copy.clone(), self.clock.get()));
        Ok(())
    }

    async fn is_key_on_its_way(&self) -> Result<bool, NotSaved> {
        let sealed = self.sealed.borrow();
        let newest = sealed.iter().map(|(_, at)| *at).max();
        Ok(newest
            .is_some_and(|at| self.clock.get().duration_since(at) < SignedDuration::from_mins(2)))
    }

    async fn has_sealed(&self, root_key: &str) -> Result<SealedState, NotSaved> {
        let sealed = self.sealed.borrow();
        let Some((_, made)) = sealed.iter().find(|(copy, _)| copy.root_key == root_key) else {
            return Ok(SealedState::NoCopy);
        };
        let is_older = sealed.iter().any(|(_, other)| other > made);
        self.seen_at
            .borrow_mut()
            .insert(root_key.to_owned(), self.clock.get());
        Ok(if is_older {
            SealedState::Older
        } else {
            SealedState::Newest
        })
    }
}

struct Counting(Cell<u8>);

impl Entropy for Counting {
    fn fill(&self, into: &mut [u8]) {
        self.0.set(self.0.get().wrapping_add(1));
        into.fill(self.0.get());
    }
}

fn release(version: &str) -> Release {
    Release::parse(version).unwrap()
}

struct Cloud {
    platform: Platform,
    book: Book,
    sealing: SealingKey,
    clock: Rc<Cell<Timestamp>>,
}

impl Cloud {
    fn new() -> Self {
        let instance = Instance {
            script: "studio-one".to_owned(),
            bucket: "studio-one-files".to_owned(),
            hostname: "one.example.com".to_owned(),
            release: Some(release("1.0.0")),
            door: Door::Closed,
            number: 1,
        };
        let clock = Rc::new(Cell::new(NOW));
        let sealing = OfflineKey::from_seed(Zeroizing::new([7; 64])).sealing_key();
        Self {
            platform: Platform::default(),
            book: Book {
                kept: RefCell::new((instance, Operation::begin(Kind::Create, NOW))),
                loses: Cell::new(None),
                saves: Cell::new(0),
                sealed: RefCell::new(Vec::new()),
                seen_at: RefCell::new(BTreeMap::new()),
                clock: Rc::clone(&clock),
                refuses_sealed: Cell::new(false),
            },
            sealing,
            clock,
        }
    }

    fn running() -> Self {
        let cloud = Self::new();
        assert_eq!(cloud.run(Kind::Create), State::Done);
        cloud.platform.is_set_up.set(true);
        cloud
    }

    /// Reads everything anew before each step, as after a crash.
    fn run(&self, kind: Kind) -> State {
        self.clock.set(NOW);
        self.book.kept.borrow_mut().1 = Operation::begin(kind, NOW);
        self.platform.calls.set(0);
        self.book.saves.set(0);
        let entropy = Counting(Cell::new(0));
        let tools = Tools {
            host: &self.platform,
            desk: &self.book,
            entropy: &entropy,
            sealing: &self.sealing,
        };
        for _ in 0..500 {
            let (mut instance, mut operation) = self.book.kept.borrow().clone();
            let went = advance(tools, &mut instance, &mut operation).now_or_never();
            let went = went.unwrap();
            if let Ok(Some(wait)) = went
                && wait > SignedDuration::ZERO
            {
                let at = self.clock.get().checked_add(wait).unwrap_or(Timestamp::MAX);
                self.clock.set(at);
            }
            if went == Ok(None) {
                return operation.state;
            }
        }
        panic!("it never ends");
    }

    fn assert_sealed_copy_opens_to_the_root_in_force(&self) {
        let secrets = self.platform.secrets.borrow();
        let root_text = secrets
            .get("studio-one")
            .and_then(|map| map.get("ROOT_SECRET"))
            .expect("a root key was given");
        let key = OfflineKey::from_seed(Zeroizing::new([7; 64]));
        let opened = self
            .book
            .sealed
            .borrow()
            .iter()
            .filter_map(|(copy, _)| key.open("studio-one", &copy.sealed).ok())
            .any(|root| root.text().reveal() == root_text);
        assert!(opened, "a kept copy opens to the root key in force");
    }

    fn instance(&self) -> Instance {
        self.book.kept.borrow().0.clone()
    }

    fn runs(&self) -> Option<Release> {
        self.platform.scripts.borrow().get("studio-one").cloned()
    }
}

fn upgrade() -> Kind {
    Kind::Upgrade {
        to: release("2.0.0"),
    }
}

#[test]
fn a_company_is_made_upgraded_and_put_back() {
    let cloud = Cloud::running();
    assert_eq!(cloud.instance().door, Door::Open);
    assert_eq!(cloud.platform.roots_given.get(), 1);
    assert_eq!(cloud.run(upgrade()), State::Done);
    assert_eq!(cloud.instance().release, Some(release("2.0.0")));
    let back = Kind::RollBack {
        to: release("1.0.0"),
    };
    assert_eq!(cloud.run(back), State::Done);
    assert_eq!(cloud.runs(), Some(release("1.0.0")));
}

#[test]
fn a_company_is_stopped_opened_again_and_removed() {
    let cloud = Cloud::running();
    assert_eq!(cloud.run(Kind::Suspend), State::Done);
    assert_eq!(cloud.instance().door, Door::Closed);
    assert_eq!(cloud.run(Kind::Resume), State::Done);
    assert_eq!(cloud.instance().door, Door::Open);
    assert_eq!(cloud.run(Kind::Delete), State::Done);
    assert_eq!((cloud.runs(), cloud.instance().door), (None, Door::Closed));
    assert!(cloud.platform.buckets.borrow().is_empty());
}

#[test]
fn a_crash_at_any_call_or_before_any_save_changes_nothing_in_the_end() {
    let plain = Cloud::running();
    plain.run(upgrade());
    for at in 0..12 {
        for is_after in [false, true] {
            let cloud = Cloud::new();
            let fault = Some((at, is_after, HostFault::Later));
            cloud.platform.fails_at.set(fault);
            assert_eq!(cloud.run(Kind::Create), State::Done, "{at}");
            cloud.assert_sealed_copy_opens_to_the_root_in_force();
            cloud.platform.is_set_up.set(true);
            assert_eq!(cloud.run(upgrade()), State::Done, "{at}");
            assert_eq!(cloud.instance(), plain.instance());
        }
        let cloud = Cloud::new();
        cloud.book.loses.set(Some(at));
        assert_eq!(cloud.run(Kind::Create), State::Done, "{at}");
        cloud.assert_sealed_copy_opens_to_the_root_in_force();
        cloud.platform.is_set_up.set(true);
        assert_eq!(cloud.run(upgrade()), State::Done, "{at}");
        assert_eq!(cloud.instance(), plain.instance());
    }
}

#[test]
fn an_ill_release_is_put_back_by_itself() {
    let cloud = Cloud::running();
    cloud.platform.ill.borrow_mut().insert("2.0.0".to_owned());
    assert_eq!(cloud.run(upgrade()), State::Failed);
    assert_eq!(cloud.instance().release, Some(release("1.0.0")));
    assert_eq!(cloud.runs(), Some(release("1.0.0")));
    // If that one does not come up either, a person has to look.
    cloud.platform.ill.borrow_mut().insert("1.0.0".to_owned());
    assert_eq!(cloud.run(upgrade()), State::NeedsPerson);
}

#[test]
fn a_moment_without_an_answer_does_not_leave_an_ill_release_there() {
    for at in 0..30 {
        let cloud = Cloud::running();
        cloud.platform.ill.borrow_mut().insert("2.0.0".to_owned());
        let fault = Some((at, false, HostFault::Later));
        cloud.platform.fails_at.set(fault);
        assert_eq!(cloud.run(upgrade()), State::Failed, "{at}");
        assert_eq!(cloud.runs(), Some(release("1.0.0")));
    }
}

#[test]
fn one_without_data_is_upgraded_without_a_backup() {
    let cloud = Cloud::running();
    cloud.platform.is_set_up.set(false);
    cloud.platform.backups_fail.set(true);
    assert_eq!(cloud.run(upgrade()), State::Done);
}

#[test]
fn without_a_backup_nothing_is_upgraded() {
    let cloud = Cloud::running();
    cloud.platform.backups_fail.set(true);
    assert_eq!(cloud.run(upgrade()), State::Failed);
    assert_eq!(cloud.runs(), Some(release("1.0.0")));
}

#[test]
fn a_clear_no_and_a_lost_root_key_are_for_a_person() {
    let cloud = Cloud::running();
    let no = Some((1, false, HostFault::NO));
    cloud.platform.fails_at.set(no);
    assert_eq!(cloud.run(upgrade()), State::NeedsPerson);
    cloud.platform.fails_at.set(None);
    cloud.platform.secrets.borrow_mut().remove("studio-one");
    assert_eq!(cloud.run(Kind::Create), State::NeedsPerson);
    assert_eq!(cloud.platform.roots_given.get(), 1);
}

#[test]
fn it_waits_longer_after_each_failure_and_gives_up_in_the_end() {
    let waits: Vec<_> = [1, 2, 3, 9, 40].map(|n| pause(n).as_secs()).into();
    assert_eq!(waits, [30, 60, 120, 1800, 1800]);
    let mut operation = Operation::begin(Kind::Suspend, NOW);
    for _ in 1..TRIES {
        try_again(&mut operation, None);
        assert_eq!(operation.state, State::Running);
    }
    try_again(&mut operation, None);
    assert_eq!(operation.state, State::NeedsPerson);
}

#[test]
fn a_roll_back_that_does_not_come_up_is_put_back_and_fails() {
    let cloud = Cloud::running();
    assert_eq!(cloud.run(upgrade()), State::Done);
    cloud.platform.ill.borrow_mut().insert("1.0.0".to_owned());
    let back = Kind::RollBack {
        to: release("1.0.0"),
    };
    assert_eq!(cloud.run(back), State::Failed);
    assert_eq!(cloud.instance().release, Some(release("2.0.0")));
    assert_eq!(cloud.runs(), Some(release("2.0.0")));
}

#[test]
fn a_roll_back_to_the_same_release_that_fails_waits_for_a_person() {
    let cloud = Cloud::running();
    cloud.platform.ill.borrow_mut().insert("1.0.0".to_owned());
    let back = Kind::RollBack {
        to: release("1.0.0"),
    };
    assert_eq!(cloud.run(back), State::NeedsPerson);
    assert_eq!(cloud.instance().release, Some(release("1.0.0")));
}

#[test]
fn a_fault_word_carries_only_the_place_and_code() {
    assert_eq!(HostFault::Later.word(), "later");
    assert_eq!(HostFault::NO.word(), "no");
    assert_eq!(
        HostFault::No {
            status: Some(403),
            code: Some(10_000),
        }
        .word(),
        "no:403:10000"
    );
    assert_eq!(
        HostFault::No {
            status: Some(403),
            code: None,
        }
        .word(),
        "no:403"
    );
}

#[test]
fn a_copy_is_kept_before_the_key_is_given() {
    let cloud = Cloud::new();
    cloud.book.refuses_sealed.set(true);
    let entropy = Counting(Cell::new(0));
    let tools = Tools {
        host: &cloud.platform,
        desk: &cloud.book,
        entropy: &entropy,
        sealing: &cloud.sealing,
    };
    let mut saw_not_saved = false;
    for _ in 0..20 {
        let (mut instance, mut operation) = cloud.book.kept.borrow().clone();
        match advance(tools, &mut instance, &mut operation)
            .now_or_never()
            .unwrap()
        {
            Err(NotSaved) => {
                saw_not_saved = true;
                break;
            }
            Ok(None) => break,
            Ok(Some(_)) => {}
        }
    }
    assert!(saw_not_saved);
    assert_eq!(cloud.platform.root_attempts.get(), 0, "no secret was put");
    assert!(
        cloud
            .platform
            .secrets
            .borrow()
            .get("studio-one")
            .is_none_or(|secrets| !secrets.contains_key("ROOT_SECRET"))
    );
    assert!(cloud.book.sealed.borrow().is_empty());
}

#[test]
fn while_a_key_is_on_its_way_no_second_is_given_and_a_lost_one_is_replaced() {
    let cloud = Cloud::new();
    cloud
        .platform
        .fails_at
        .set(Some((4, false, HostFault::Later)));
    let entropy = Counting(Cell::new(0));
    let tools = Tools {
        host: &cloud.platform,
        desk: &cloud.book,
        entropy: &entropy,
        sealing: &cloud.sealing,
    };
    let mut clock = NOW;
    for _ in 0..300 {
        cloud.clock.set(clock);
        let before = clock;
        let (mut instance, mut operation) = cloud.book.kept.borrow().clone();
        let went = advance(tools, &mut instance, &mut operation)
            .now_or_never()
            .unwrap();
        let Ok(Some(wait)) = went else {
            if went == Ok(None) {
                break;
            }
            continue;
        };
        if wait > SignedDuration::ZERO {
            clock = clock.checked_add(wait).unwrap_or(Timestamp::MAX);
        }
        cloud.clock.set(clock);
        assert_no_second_key(&cloud, before);
    }
    assert_eq!(cloud.platform.root_attempts.get(), 2);
    assert_eq!(cloud.platform.roots_given.get(), 1);
    assert_eq!(cloud.book.sealed.borrow().len(), 2);
    assert_eq!(cloud.book.kept.borrow().1.state, State::Done);
    cloud.assert_sealed_copy_opens_to_the_root_in_force();
}

fn assert_no_second_key(cloud: &Cloud, before: Timestamp) {
    let has_root = cloud
        .platform
        .secrets
        .borrow()
        .get("studio-one")
        .is_some_and(|secrets| secrets.contains_key("ROOT_SECRET"));
    if has_root
        || cloud.platform.root_attempts.get() == 0
        || before.duration_since(NOW) >= SignedDuration::from_mins(2)
    {
        return;
    }
    assert_eq!(
        cloud.platform.root_attempts.get(),
        1,
        "no second key while one is on its way"
    );
    assert_eq!(cloud.book.sealed.borrow().len(), 1);
}

#[test]
fn an_instance_with_a_key_and_no_copy_waits_for_a_person() {
    let cloud = Cloud::running();
    cloud.book.sealed.borrow_mut().clear();
    assert_eq!(cloud.run(Kind::Create), State::NeedsPerson);
    assert_eq!(
        cloud.book.kept.borrow().1.last_fault.as_deref(),
        Some("no_sealed_key")
    );
}

#[test]
fn a_root_key_without_a_name_is_for_a_person() {
    let cloud = Cloud::running();
    cloud.platform.hide_root_key_name.set(true);
    assert_eq!(cloud.run(Kind::Create), State::NeedsPerson);
    assert_eq!(
        cloud.book.kept.borrow().1.last_fault.as_deref(),
        Some("root_key_not_named")
    );
}

fn step(cloud: &Cloud, tools: Tools<'_>, clock: &mut Timestamp) {
    cloud.clock.set(*clock);
    let (mut instance, mut operation) = cloud.book.kept.borrow().clone();
    let went = advance(tools, &mut instance, &mut operation)
        .now_or_never()
        .unwrap()
        .unwrap();
    if let Some(wait) = went
        && wait > SignedDuration::ZERO
    {
        *clock = clock.checked_add(wait).unwrap_or(Timestamp::MAX);
    }
    cloud.clock.set(*clock);
}

fn root_of(platform: &Platform) -> String {
    platform.secrets.borrow()["studio-one"]["ROOT_SECRET"].clone()
}

fn drive_until_held(cloud: &Cloud, tools: Tools<'_>, clock: &mut Timestamp) {
    for _ in 0..500 {
        if cloud.platform.held_roots.borrow().len() >= 2 {
            return;
        }
        step(cloud, tools, clock);
    }
}

fn drive_to_end(cloud: &Cloud, tools: Tools<'_>, clock: &mut Timestamp) {
    for _ in 0..100 {
        if cloud.book.kept.borrow().1.state != State::Running {
            return;
        }
        step(cloud, tools, clock);
    }
}

#[test]
fn two_keys_wait_for_the_newer_to_land() {
    let cloud = Cloud::new();
    cloud.platform.hold_roots.set(true);
    let entropy = Counting(Cell::new(0));
    let tools = Tools {
        host: &cloud.platform,
        desk: &cloud.book,
        entropy: &entropy,
        sealing: &cloud.sealing,
    };
    let mut clock = NOW;
    drive_until_held(&cloud, tools, &mut clock);
    assert_eq!(cloud.platform.held_roots.borrow().len(), 2);
    cloud.platform.land_oldest_root("studio-one");
    let older_name = RootKey::read(&root_of(&cloud.platform)).unwrap().name();
    step(&cloud, tools, &mut clock);
    assert_eq!(cloud.book.kept.borrow().1.state, State::Running);
    assert!(cloud.book.seen_at.borrow().contains_key(&older_name));
    cloud.platform.land_oldest_root("studio-one");
    let root_text = root_of(&cloud.platform);
    let newer_name = RootKey::read(&root_text).unwrap().name();
    drive_to_end(&cloud, tools, &mut clock);
    assert_eq!(cloud.book.kept.borrow().1.state, State::Done);
    assert_eq!(root_of(&cloud.platform), root_text);
    assert!(cloud.book.seen_at.borrow().contains_key(&newer_name));
    cloud.assert_sealed_copy_opens_to_the_root_in_force();
}
