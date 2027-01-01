use openmind_core::secret::Secret;
use serde_json::{Value, json};

use super::super::Monitoring;
use super::{cloudflare, direct_host, instance_of, packages::make_package, upload_direct};

fn given(monitoring: Option<Monitoring>) -> Vec<Value> {
    let package = make_package("1.2.3", "v1", &json!({}));
    let (mut account, fake, entropy) = direct_host(package, None, false);
    account.monitoring = monitoring;
    let host = cloudflare(&account, &fake, &entropy);
    upload_direct(&host, &instance_of("studio-one", 1));
    let world = fake.world.borrow();
    let bindings = world.scripts["studio-one"].bindings.iter();
    let is_ours = |binding: &&Value| {
        let name = binding["name"].as_str();
        name.is_some_and(|name| name.starts_with("OTEL_"))
    };
    bindings.filter(is_ours).cloned().collect()
}

#[test]
fn each_instance_is_told_where_to_send_its_measurements() {
    let endpoint = "https://otel.example.com".to_owned();
    let headers = Some(Secret::new("authorization=Bearer%20key".to_owned()));
    let all = given(Some(Monitoring { endpoint, headers }));
    let expected = json!([
        { "type": "plain_text", "name": "OTEL_EXPORTER_OTLP_ENDPOINT", "text": "https://otel.example.com" },
        { "type": "plain_text", "name": "OTEL_SERVICE_NAME", "text": "studio-one" },
        { "type": "secret_text", "name": "OTEL_EXPORTER_OTLP_HEADERS", "text": "authorization=Bearer%20key" },
    ]);
    assert_eq!(json!(all), expected);
    assert_eq!(given(None), Vec::<Value>::new());
}
