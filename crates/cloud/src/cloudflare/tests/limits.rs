use std::collections::BTreeSet;

use futures_util::FutureExt;
use serde_json::json;

use super::{cloudflare, direct_host, instance_of, packages::make_package, release, upload_direct};
use crate::run::Host;

#[test]
fn two_instances_never_share_a_rate_limit_number() {
    let ratelimits = json!({
        "ratelimits": [
            { "name": "SIGN_IN_LIMIT", "namespace_id": "1001", "simple": { "limit": 30, "period": 60 } },
            { "name": "PUBLIC_LIMIT", "namespace_id": "1002", "simple": { "limit": 120, "period": 60 } }
        ]
    });
    let package = make_package("1.2.3", "v1", &ratelimits);
    let (account, fake, entropy) = direct_host(package, None, false);
    let host = cloudflare(&account, &fake, &entropy);
    let one = instance_of("studio-one", 1);
    let two = instance_of("studio-two", 2);
    upload_direct(&host, &one);
    upload_direct(&host, &two);
    let world = fake.world.borrow();
    let ids = |script: &str| -> Vec<String> {
        world.scripts[script]
            .bindings
            .iter()
            .filter(|binding| binding["type"] == "ratelimit")
            .map(|binding| binding["namespace_id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(ids("studio-one"), ["101", "102"]);
    assert_eq!(ids("studio-two"), ["201", "202"]);
    let unique: BTreeSet<String> = ids("studio-one")
        .into_iter()
        .chain(ids("studio-two"))
        .collect();
    assert_eq!(unique.len(), 4);
}

#[test]
fn more_than_99_rate_limits_are_refused() {
    let limits: Vec<_> = (0..100)
        .map(|index| {
            json!({
                "name": format!("LIMIT_{index}"),
                "namespace_id": index.to_string(),
                "simple": { "limit": 30, "period": 60 }
            })
        })
        .collect();
    let package = make_package("1.2.3", "v1", &json!({ "ratelimits": limits }));
    let (account, fake, entropy) = direct_host(package, None, false);
    let host = cloudflare(&account, &fake, &entropy);
    let instance = instance_of("studio-one", 1);
    host.ensure_bucket(&instance.bucket)
        .now_or_never()
        .unwrap()
        .unwrap();
    let outcome = host
        .put_script(&instance, &release("1.2.3"))
        .now_or_never()
        .unwrap();
    assert!(outcome.is_err());
}
