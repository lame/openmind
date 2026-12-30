//! What an operator asked for, read from the path, the query and the body.

use openmind_cloud::operation::Release;
use openmind_cloud::run::Door;
use serde::{Deserialize, Serialize};

const BODY_LIMIT: usize = 16 * 1024;
const PACKAGE_LIMIT: usize = 32 * 1024 * 1024;
const DEFAULT_AUDIT: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mistake {
    NotFound,
    BadBody,
    TooLarge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Accounts,
    AddAccount(AddAccount),
    Instances,
    Instance(String),
    AddInstance(AddInstance),
    Upgrade { id: String, release: Release },
    RollBack { id: String, release: Release },
    Suspend { id: String },
    Resume { id: String },
    Delete { id: String, name: String },
    Door { id: String, door: Door },
    SetUpCode { id: String },
    TryAgain { id: String },
    LetGo { id: String },
    Releases,
    PutRelease,
    Offer { release: Release },
    Withdraw { release: Release },
    Audit { at_most: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddAccount {
    pub company_name: String,
    pub owner_email: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddInstance {
    pub account_id: String,
    pub name: String,
    pub ring: u8,
    pub release: Release,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithRelease {
    pub release: Release,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithDoor {
    pub door: Door,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithName {
    pub name: String,
}

pub fn body_limit(method: &str, path: &str) -> usize {
    if method == "PUT" && path == "/v1/releases" {
        PACKAGE_LIMIT
    } else {
        BODY_LIMIT
    }
}

pub fn asked(method: &str, path: &str, query: Option<&str>, body: &[u8]) -> Result<Asked, Mistake> {
    if body.len() > body_limit(method, path) {
        return Err(Mistake::TooLarge);
    }
    let Some(rest) = path.strip_prefix("/v1/") else {
        return Err(Mistake::NotFound);
    };
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err(Mistake::NotFound);
    }
    match (method, parts.as_slice()) {
        ("GET", ["accounts"]) => Ok(Asked::Accounts),
        ("POST", ["accounts"]) => parse(body).map(Asked::AddAccount),
        ("GET", ["instances"]) => Ok(Asked::Instances),
        ("POST", ["instances"]) => parse(body).map(Asked::AddInstance),
        ("GET", ["instances", id]) => Ok(Asked::Instance((*id).to_owned())),
        (method, ["instances", id, what]) => instance_action(method, id, what, body),
        (method, ["operations", id, what]) => operation_action(method, id, what, body),
        ("GET", ["releases"]) => Ok(Asked::Releases),
        ("PUT", ["releases"]) => Ok(Asked::PutRelease),
        (method, ["releases", release, what]) => release_action(method, release, what, body),
        ("GET", ["audit"]) => Ok(Asked::Audit {
            at_most: audit_limit(query)?,
        }),
        _ => Err(Mistake::NotFound),
    }
}

fn instance_action(method: &str, id: &str, what: &str, body: &[u8]) -> Result<Asked, Mistake> {
    let id = id.to_owned();
    match (method, what) {
        ("POST", "upgrade") => with_release(body).map(|release| Asked::Upgrade { id, release }),
        ("POST", "roll-back") => with_release(body).map(|release| Asked::RollBack { id, release }),
        ("POST", "suspend") => no_body(body).map(|()| Asked::Suspend { id }),
        ("POST", "resume") => no_body(body).map(|()| Asked::Resume { id }),
        ("POST", "delete") => parse::<WithName>(body).map(|with| Asked::Delete {
            id,
            name: with.name,
        }),
        ("POST", "door") => parse::<WithDoor>(body).map(|with| Asked::Door {
            id,
            door: with.door,
        }),
        ("POST", "set-up-code") => no_body(body).map(|()| Asked::SetUpCode { id }),
        _ => Err(Mistake::NotFound),
    }
}

fn operation_action(method: &str, id: &str, what: &str, body: &[u8]) -> Result<Asked, Mistake> {
    let id = id.to_owned();
    match (method, what) {
        ("POST", "try-again") => no_body(body).map(|()| Asked::TryAgain { id }),
        ("POST", "let-go") => no_body(body).map(|()| Asked::LetGo { id }),
        _ => Err(Mistake::NotFound),
    }
}

fn release_action(method: &str, release: &str, what: &str, body: &[u8]) -> Result<Asked, Mistake> {
    let release = Release::parse(release).ok_or(Mistake::NotFound)?;
    match (method, what) {
        ("POST", "offer") => no_body(body).map(|()| Asked::Offer { release }),
        ("POST", "withdraw") => no_body(body).map(|()| Asked::Withdraw { release }),
        _ => Err(Mistake::NotFound),
    }
}

fn with_release(body: &[u8]) -> Result<Release, Mistake> {
    parse::<WithRelease>(body).map(|with| with.release)
}

fn parse<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, Mistake> {
    serde_json::from_slice(body).map_err(|_| Mistake::BadBody)
}

fn no_body(body: &[u8]) -> Result<(), Mistake> {
    let text = std::str::from_utf8(body).map_err(|_| Mistake::BadBody)?;
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        Ok(())
    } else {
        Err(Mistake::BadBody)
    }
}

fn audit_limit(query: Option<&str>) -> Result<u32, Mistake> {
    let mut at_most = None;
    for pair in query
        .unwrap_or_default()
        .split('&')
        .filter(|pair| !pair.is_empty())
    {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == "at_most" {
            let parsed = value.parse::<u32>().map_err(|_| Mistake::BadBody)?;
            at_most = Some(parsed);
        }
    }
    Ok(at_most.unwrap_or(DEFAULT_AUDIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    fn release() -> Release {
        Release::parse("1.2.3").unwrap()
    }

    #[test]
    fn reads_accounts_and_instances() {
        assert_eq!(asked("GET", "/v1/accounts", None, b""), Ok(Asked::Accounts));
        let account = body(r#"{"company_name":"Harbour Yoga","owner_email":"owner@example.com"}"#);
        let wanted = AddAccount {
            company_name: "Harbour Yoga".to_owned(),
            owner_email: "owner@example.com".to_owned(),
        };
        assert_eq!(
            asked("POST", "/v1/accounts", None, &account),
            Ok(Asked::AddAccount(wanted))
        );
        assert_eq!(
            asked("GET", "/v1/instances", None, b""),
            Ok(Asked::Instances)
        );
        assert_eq!(
            asked("GET", "/v1/instances/ins_1", None, b""),
            Ok(Asked::Instance("ins_1".to_owned()))
        );
        let instance =
            body(r#"{"account_id":"acc_1","name":"harbour-yoga","ring":1,"release":"1.2.3"}"#);
        let wanted = AddInstance {
            account_id: "acc_1".to_owned(),
            name: "harbour-yoga".to_owned(),
            ring: 1,
            release: release(),
        };
        assert_eq!(
            asked("POST", "/v1/instances", None, &instance),
            Ok(Asked::AddInstance(wanted))
        );
        assert_eq!(
            asked("GET", "/v1/instances/ins_1", None, b"ignored"),
            Ok(Asked::Instance("ins_1".to_owned()))
        );
    }

    #[test]
    fn reads_an_instances_actions() {
        let release_body = body(r#"{"release":"1.2.3"}"#);
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/upgrade", None, &release_body),
            Ok(Asked::Upgrade {
                id: "ins_1".to_owned(),
                release: release()
            })
        );
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/roll-back", None, &release_body),
            Ok(Asked::RollBack {
                id: "ins_1".to_owned(),
                release: release()
            })
        );
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/suspend", None, b""),
            Ok(Asked::Suspend {
                id: "ins_1".to_owned()
            })
        );
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/resume", None, b""),
            Ok(Asked::Resume {
                id: "ins_1".to_owned()
            })
        );
        let delete = body(r#"{"name":"harbour-yoga"}"#);
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/delete", None, &delete),
            Ok(Asked::Delete {
                id: "ins_1".to_owned(),
                name: "harbour-yoga".to_owned()
            })
        );
        let door = body(r#"{"door":"read_only"}"#);
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/door", None, &door),
            Ok(Asked::Door {
                id: "ins_1".to_owned(),
                door: Door::ReadOnly
            })
        );
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/set-up-code", None, b"{}"),
            Ok(Asked::SetUpCode {
                id: "ins_1".to_owned()
            })
        );
    }

    #[test]
    fn reads_operations_releases_and_audit() {
        assert_eq!(
            asked("POST", "/v1/operations/opr_1/try-again", None, b""),
            Ok(Asked::TryAgain {
                id: "opr_1".to_owned()
            })
        );
        assert_eq!(
            asked("POST", "/v1/operations/opr_1/let-go", None, b""),
            Ok(Asked::LetGo {
                id: "opr_1".to_owned()
            })
        );
        assert_eq!(asked("GET", "/v1/releases", None, b""), Ok(Asked::Releases));
        assert_eq!(
            asked("PUT", "/v1/releases", None, b"bytes"),
            Ok(Asked::PutRelease)
        );
        assert_eq!(
            asked("POST", "/v1/releases/1.2.3/offer", None, b""),
            Ok(Asked::Offer { release: release() })
        );
        assert_eq!(
            asked("POST", "/v1/releases/1.2.3/withdraw", None, b" "),
            Ok(Asked::Withdraw { release: release() })
        );
        assert_eq!(
            asked("GET", "/v1/audit", Some("at_most=12"), b""),
            Ok(Asked::Audit { at_most: 12 })
        );
        assert_eq!(
            asked("GET", "/v1/audit", None, b""),
            Ok(Asked::Audit {
                at_most: DEFAULT_AUDIT
            })
        );
    }

    #[test]
    fn refuses_unknown_addresses() {
        assert_eq!(
            asked("GET", "/v2/accounts", None, b""),
            Err(Mistake::NotFound)
        );
        assert_eq!(
            asked("GET", "/v1/nothing", None, b""),
            Err(Mistake::NotFound)
        );
        assert_eq!(
            asked("DELETE", "/v1/accounts", None, b""),
            Err(Mistake::NotFound)
        );
        assert_eq!(
            asked("GET", "/v1/instances/", None, b""),
            Err(Mistake::NotFound)
        );
        assert_eq!(
            asked("POST", "/v1/releases/not.a.version/offer", None, b""),
            Err(Mistake::NotFound)
        );
        assert_eq!(
            asked("GET", "/v1/instances/ins_1", None, b""),
            Ok(Asked::Instance("ins_1".to_owned()))
        );
    }

    #[test]
    fn refuses_bad_bodies_and_unknown_fields() {
        let missing = body(r#"{"company_name":"x"}"#);
        assert_eq!(
            asked("POST", "/v1/accounts", None, &missing),
            Err(Mistake::BadBody)
        );
        let extra = body(r#"{"company_name":"x","owner_email":"an@example.com","more":1}"#);
        assert_eq!(
            asked("POST", "/v1/accounts", None, &extra),
            Err(Mistake::BadBody)
        );
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/suspend", None, b"not json"),
            Err(Mistake::BadBody)
        );
        assert_eq!(
            asked("GET", "/v1/audit", Some("at_most=many"), b""),
            Err(Mistake::BadBody)
        );
        let bad_door = body(r#"{"door":"ajar"}"#);
        assert_eq!(
            asked("POST", "/v1/instances/ins_1/door", None, &bad_door),
            Err(Mistake::BadBody)
        );
    }

    #[test]
    fn refuses_a_body_over_the_limit() {
        let too_long = vec![b' '; BODY_LIMIT.saturating_add(1)];
        assert_eq!(
            asked("POST", "/v1/accounts", None, &too_long),
            Err(Mistake::TooLarge)
        );
        assert_eq!(body_limit("PUT", "/v1/releases"), PACKAGE_LIMIT);
        let huge = vec![0; PACKAGE_LIMIT.saturating_add(1)];
        assert_eq!(
            asked("PUT", "/v1/releases", None, &huge),
            Err(Mistake::TooLarge)
        );
    }
}
