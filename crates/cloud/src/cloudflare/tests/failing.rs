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
