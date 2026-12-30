//! What the control Worker must be given, and the names it logs when one is missing.

use openmind_cloud::package::TrustedKey;
use openmind_core::secret::Secret;
use openmind_ports::http::Url;
use serde::Deserialize;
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
    pub cloudflare_api: Url,
    pub token: Secret,
    pub operators: Vec<Operator>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeySpec {
    name: String,
    public_key: String,
}

impl Settings {
    pub fn read(env: &Env) -> Result<Self, &'static str> {
        check_bindings(env)?;
        let account_id = said(env, "ACCOUNT_ID")?;
        let namespace = said(env, "NAMESPACE")?;
        let domain = said(env, "DOMAIN")?;
        let keys = said(env, "RELEASE_KEYS")?;
        let release_keys = parse_keys(&keys).map_err(|()| "RELEASE_KEYS")?;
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
            cloudflare_api,
            token,
            operators,
        })
    }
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

fn parse_keys(text: &str) -> Result<Vec<TrustedKey>, ()> {
    let specs: Vec<KeySpec> = serde_json::from_str(text).map_err(|_| ())?;
    Ok(specs
        .into_iter()
        .map(|spec| TrustedKey {
            name: spec.name,
            public_key: spec.public_key,
        })
        .collect())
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
    fn reads_release_keys_and_refuses_other_shapes() {
        let text = r#"[{"name":"the key","public_key":"made-up-key"}]"#;
        let keys = parse_keys(text).unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].name, "the key");
        assert_eq!(keys[0].public_key, "made-up-key");
        for bad in [
            "",
            "{}",
            r#"[{"name":"x"}]"#,
            r#"[{"name":"x","public_key":"y","more":1}]"#,
        ] {
            assert!(parse_keys(bad).is_err(), "{bad}");
        }
    }
}
