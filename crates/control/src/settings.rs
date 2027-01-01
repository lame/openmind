//! What the control Worker must be given, and the names it logs when one is missing.

use openmind_cloud::cloudflare::Monitoring;
use openmind_cloud::package::TrustedKey;
use openmind_core::offline::SealingKey;
use openmind_core::secret::Secret;
use openmind_ports::http::Url;
use worker::Env;
use worker::js_sys::Reflect;
use worker::wasm_bindgen::JsValue;

const DEFAULT_API: &str = "https://api.cloudflare.com/client/v4";
const BINDINGS: [&str; 5] = [
    "CONTROL_ROOM",
    "RELEASES",
    "DIRECTORY",
    "DISPATCH",
    "OPERATOR_LIMIT",
];
const KEY_LENGTH: usize = 43;

#[derive(Clone, Debug)]
pub struct Operator {
    pub name: String,
    pub hash: String,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub account_id: String,
    pub namespace: String,
    pub domain: String,
    pub release_keys: Vec<TrustedKey>,
    pub sealing_key: SealingKey,
    pub cloudflare_api: Url,
    pub token: Secret,
    pub operators: Vec<Operator>,
    pub monitoring: Option<Monitoring>,
}

impl Settings {
    pub fn read(env: &Env) -> Result<Self, &'static str> {
        check_bindings(env)?;
        let account_id = said(env, "ACCOUNT_ID")?;
        let namespace = said(env, "NAMESPACE")?;
        let domain = said(env, "DOMAIN")?;
        let key = said(env, "RELEASE_KEY")?;
        let mut release_keys = vec![parse_key_line(&key).map_err(|()| "RELEASE_KEY")?];
        if let Some(next) = optional_said(env, "RELEASE_KEY_NEXT") {
            release_keys.push(parse_key_line(&next).map_err(|()| "RELEASE_KEY_NEXT")?);
        }
        let offline = said(env, "OFFLINE_KEY")?;
        let sealing_key = SealingKey::read_line(&offline).map_err(|_| "OFFLINE_KEY")?;
        let token = Secret::new(said(env, "CLOUDFLARE_TOKEN")?);
        let lines = said(env, "OPERATORS")?;
        let operators = parse_operators(&lines).map_err(|()| "OPERATORS")?;
        let api = optional_said(env, "CLOUDFLARE_API").unwrap_or_else(|| DEFAULT_API.to_owned());
        let cloudflare_api = Url::parse(&api).ok_or("CLOUDFLARE_API")?;
        Ok(Self {
            account_id,
            namespace,
            domain,
            release_keys,
            sealing_key,
            cloudflare_api,
            token,
            operators,
            monitoring: monitoring(env)?,
        })
    }
}

/// Each instance gets it with its next release.
fn monitoring(env: &Env) -> Result<Option<Monitoring>, &'static str> {
    const ENDPOINT: &str = "OTEL_EXPORTER_OTLP_ENDPOINT";
    let Some(endpoint) = optional_said(env, ENDPOINT) else {
        return Ok(None);
    };
    Url::parse(&endpoint).ok_or(ENDPOINT)?;
    let headers = optional_said(env, "OTEL_EXPORTER_OTLP_HEADERS").map(Secret::new);
    Ok(Some(Monitoring { endpoint, headers }))
}

fn check_bindings(env: &Env) -> Result<(), &'static str> {
    for name in BINDINGS {
        let value = Reflect::get(env, &JsValue::from_str(name)).map_err(|_| name)?;
        if value.is_undefined() || value.is_null() {
            return Err(name);
        }
    }
    Ok(())
}

fn said(env: &Env, name: &'static str) -> Result<String, &'static str> {
    optional_said(env, name).ok_or(name)
}

fn optional_said(env: &Env, name: &'static str) -> Option<String> {
    env.var(name)
        .ok()
        .map(|value| value.to_string())
        .filter(|value| !value.is_empty())
}

fn parse_key_line(text: &str) -> Result<TrustedKey, ()> {
    let mut parts = text.split_whitespace();
    let name = parts.next().ok_or(())?;
    let public_key = parts.next().ok_or(())?;
    if parts.next().is_some() || name.is_empty() || public_key.is_empty() {
        return Err(());
    }
    Ok(TrustedKey {
        name: name.to_owned(),
        public_key: public_key.to_owned(),
    })
}

fn parse_operators(text: &str) -> Result<Vec<Operator>, ()> {
    let mut operators = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let mut parts = line.split_whitespace();
        let name = parts.next().ok_or(())?;
        let hash = parts.next().ok_or(())?;
        if parts.next().is_some() || name.is_empty() || !is_hash(hash) {
            return Err(());
        }
        operators.push(Operator {
            name: name.to_owned(),
            hash: hash.to_owned(),
        });
    }
    if operators.is_empty() {
        return Err(());
    }
    Ok(operators)
}

fn is_hash(text: &str) -> bool {
    text.len() == KEY_LENGTH
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_operator_lines_and_refuses_bad_ones() {
        let hash = "A".repeat(43);
        let text = format!("ana@example.com {hash}\n\nops@example.com {hash}\n");
        let found = parse_operators(&text).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "ana@example.com");
        assert_eq!(found[0].hash, hash);
        for bad in [
            "",
            "no-hash",
            "two words here",
            &format!("ana {}", "A".repeat(42)),
        ] {
            assert!(parse_operators(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_a_release_key_line_and_refuses_other_shapes() {
        let key = parse_key_line("  the-made-up-key  made-up-key ").unwrap();
        assert_eq!(key.name, "the-made-up-key");
        assert_eq!(key.public_key, "made-up-key");
        for bad in [
            "",
            "{}",
            "onlyone",
            "a b c",
            r#"[{"name":"x","public_key":"y"}]"#,
        ] {
            assert!(parse_key_line(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_wrangler_config_uses_our_own_limit_namespace_and_one_line_keys() {
        let config = include_str!("../wrangler.jsonc");
        assert!(config.contains(r#""namespace_id": "1""#));
        assert!(config.contains(r#""RELEASE_KEY":"#));
        assert!(config.contains("OFFLINE_KEY"));
        assert!(!config.contains("RELEASE_KEYS"));
    }
}
