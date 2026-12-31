use futures_util::FutureExt;
use serde_json::json;

use super::{cloudflare, direct_host, packages::make_package};
use crate::run::Host;

const BUCKET: &str = "instance-studio-one";

fn host_with_objects() -> (
    super::Account,
    super::Fake,
    openmind_testkit::ambient::CountedBytes,
) {
    let package = make_package("1.2.3", "v1", &json!({}));
    let (account, fake, entropy) = direct_host(package, None, false);
    fake.world
        .borrow_mut()
        .put_object(BUCKET, "a-file", b"data");
    (account, fake, entropy)
}

#[test]
fn a_bucket_removal_waits_for_its_running_job() {
    let (account, fake, entropy) = host_with_objects();
    fake.world.borrow_mut().initial_job_looks = 2;
    let host = cloudflare(&account, &fake, &entropy);
    let remove = || host.remove_bucket(BUCKET).now_or_never().unwrap().unwrap();
    assert!(!remove());
    assert_eq!(fake.world.borrow().prefix_delete_jobs_made, 1);
    assert!(!remove());
    assert!(!remove());
    assert_eq!(fake.world.borrow().prefix_delete_jobs_made, 1);
    assert!(remove());
    let world = fake.world.borrow();
    assert_eq!(world.prefix_delete_jobs_made, 1);
    assert!(!world.buckets.contains_key(BUCKET));
}

#[test]
fn a_bucket_removal_job_answer_429_is_false() {
    let (account, fake, entropy) = host_with_objects();
    fake.world.borrow_mut().fail_at = Some((2, 429));
    let host = cloudflare(&account, &fake, &entropy);
    let outcome = host.remove_bucket(BUCKET).now_or_never().unwrap().unwrap();
    assert!(!outcome);
    let world = fake.world.borrow();
    assert_eq!(world.prefix_delete_jobs_made, 0);
    assert_eq!(
        world
            .buckets
            .get(BUCKET)
            .map(std::collections::BTreeMap::len),
        Some(1)
    );
}
