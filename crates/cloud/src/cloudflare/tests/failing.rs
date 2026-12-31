use crate::operation::State;

use super::{Door, InstanceState, Life, release};

#[test]
fn a_create_failing_once_at_each_call_still_ends() {
    let baseline = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    baseline.drive();
    let calls = baseline.fake.world.borrow().http_calls;
    assert!(calls > 0);
    for at in 0..calls {
        let life = Life::new(&[("1.2.3", "1.2.3", "v1")], Some((at, 500)));
        life.drive();
        let row = life.row();
        assert_eq!(row.state, InstanceState::Running, "call {at}");
        assert_eq!(row.door, Door::Open, "call {at}");
        assert_eq!(row.release, Some(release("1.2.3")), "call {at}");
        let world = life.fake.world.borrow();
        assert_eq!(world.scripts["harbour-yoga"].release, "1.2.3", "call {at}");
        assert_eq!(
            world.directory["harbour-yoga.example.com"].door,
            Door::Open,
            "call {at}"
        );
    }
}

#[test]
fn a_clear_no_is_recorded_with_its_status_and_code_only() {
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], Some((0, 403)));
    life.drive();
    let row = life.row();
    let operation = row.operation.unwrap().operation;
    assert_eq!(operation.state, State::NeedsPerson);
    assert_eq!(operation.last_fault.as_deref(), Some("no:403:403"));
    assert!(
        !operation
            .last_fault
            .as_deref()
            .unwrap()
            .contains("made-up failure")
    );
}
