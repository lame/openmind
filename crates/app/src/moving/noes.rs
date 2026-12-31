//! A "no" that arrives while the studio stands still, and carrying it out later.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::moving::{MoveGivenOver, MoveNo, MoveNoKind};
use openmind_core::access::Actor;
use openmind_core::consent::read_stop_token;
use openmind_core::contact::Phone;
use openmind_core::id::{Id, Person};
use openmind_core::keys::RootKey;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::moves::{KeptNo, NoKind};
use openmind_ports::repos::{Repos, Store};
use serde::{Deserialize, Serialize};

use crate::consents;
use crate::marketing::sending::STOP_AT_ONCE;
use crate::texts::accounts::ANSWERS;
use crate::texts::mine::{TextAnswer, read_answer, stop as stop_texts};

const NO: u8 = 1;
const LONGEST_WAIT_MINUTES: i64 = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum KeptAction {
    Email { token: String, body: String },
    Text { name: String, body: String },
}

/// What is kept with a no so that it can be passed on later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct StoredNo {
    action: KeptAction,
    #[serde(default)]
    tries: u32,
    #[serde(default)]
    next_try_at: Option<Timestamp>,
    #[serde(default)]
    network: String,
    #[serde(default = "one")]
    times: u8,
}

fn one() -> u8 {
    NO
}

impl StoredNo {
    fn read(request_json: &str) -> Result<Self, DbFault> {
        if let Ok(stored) = serde_json::from_str(request_json) {
            return Ok(stored);
        }
        let action: KeptAction =
            serde_json::from_str(request_json).map_err(|_| DbFault::Corrupt {
                column: "request_json",
            })?;
        Ok(Self {
            action,
            tries: 0,
            next_try_at: None,
            network: String::new(),
            times: NO,
        })
    }

    fn json(&self) -> Result<String, DbFault> {
        serde_json::to_string(self).map_err(|_| DbFault::TooLarge)
    }
}

/// How long after a failed try the next one waits: a minute, then longer, up to an hour.
fn retry_wait(tries: u32) -> SignedDuration {
    let minutes = 1_i64
        .checked_shl(tries.min(6))
        .unwrap_or(LONGEST_WAIT_MINUTES)
        .min(LONGEST_WAIT_MINUTES);
    SignedDuration::from_mins(minutes)
}

/// The "no" of a "stop these emails" link, if the token is ours.
pub fn email_no(
    root: &RootKey,
    token: &str,
    body: &str,
    (at, network, times): (Timestamp, &str, u8),
) -> Option<KeptNo> {
    let person = read_stop_token(root, token)?;
    let stored = StoredNo {
        action: KeptAction::Email {
            token: token.to_owned(),
            body: body.to_owned(),
        },
        tries: 0,
        next_try_at: None,
        network: network.to_owned(),
        times,
    };
    Some(KeptNo {
        kind: NoKind::Email,
        about: person.as_str().to_owned(),
        request_json: stored.json().ok()?,
        at,
    })
}

/// What an answer to a text means for keeping.
#[derive(Debug)]
pub enum TextNo {
    NotOurs,
    Other,
    No(Box<KeptNo>),
}

/// The same for a text that says stop, at our address for answers.
pub fn text_no(
    root: &RootKey,
    (name, body): (&str, &str),
    (at, network, times): (Timestamp, &str, u8),
) -> TextNo {
    match read_answer(root, name, body) {
        TextAnswer::NotOurs => TextNo::NotOurs,
        TextAnswer::Other => TextNo::Other,
        TextAnswer::Stop(phone) => {
            let stored = StoredNo {
                action: KeptAction::Text {
                    name: name.to_owned(),
                    body: body.to_owned(),
                },
                tries: 0,
                next_try_at: None,
                network: network.to_owned(),
                times,
            };
            let Ok(request_json) = stored.json() else {
                return TextNo::Other;
            };
            TextNo::No(Box::new(KeptNo {
                kind: NoKind::Text,
                about: phone.as_str().to_owned(),
                request_json,
                at,
            }))
        }
    }
}

/// Whether this kept "no" still has to be passed on. The ones given over stay until `live`.
pub fn is_for_forward(no: &KeptNo, given_at: Option<Timestamp>) -> bool {
    given_at.is_none_or(|at| no.at > at)
}

/// Keeps it, unless the table is full and this one is new.
pub fn keep(store: &dyn Store, no: &KeptNo) -> Result<bool, DbFault> {
    let mut kept = false;
    store.change(&mut |repos| {
        kept = repos.moves().keep_no(no)?;
        Ok(openmind_ports::repos::Ending::Keep)
    })?;
    Ok(kept)
}

/// Where and how to pass a kept "no" on.
pub fn forward_of(no: &KeptNo) -> Result<(String, String), DbFault> {
    let stored = StoredNo::read(&no.request_json)?;
    Ok(match stored.action {
        KeptAction::Email { token, body } => (format!("{STOP_AT_ONCE}{token}"), body),
        KeptAction::Text { name, body } => (format!("{ANSWERS}{name}"), body),
    })
}

/// The network that the mark carries, and how many times it was passed on.
pub fn mark_of(no: &KeptNo) -> Result<(String, u8), DbFault> {
    let stored = StoredNo::read(&no.request_json)?;
    Ok((stored.network, stored.times))
}

/// The next time that this one is due.
pub fn next_try(no: &KeptNo) -> Result<Option<Timestamp>, DbFault> {
    Ok(StoredNo::read(&no.request_json)?.next_try_at)
}

/// Whether it is due now.
pub fn is_due(no: &KeptNo, now: Timestamp) -> Result<bool, DbFault> {
    Ok(next_try(no)?.is_none_or(|at| at <= now))
}

/// The same no, to be tried again later.
pub fn retry_after_failure(no: &KeptNo, now: Timestamp) -> Result<KeptNo, DbFault> {
    let mut stored = StoredNo::read(&no.request_json)?;
    let wait = retry_wait(stored.tries);
    stored.tries = stored.tries.saturating_add(1);
    stored.next_try_at = Some(after(now, wait));
    Ok(KeptNo {
        request_json: stored.json()?,
        ..no.clone()
    })
}

/// What the old side handed over, as the rows that carry it out.
pub fn kept_from_given(given: &MoveGivenOver) -> Result<Vec<KeptNo>, DbFault> {
    let mut kept = Vec::new();
    for no in &given.noes {
        let request_json = serde_json::to_string(&no.request).map_err(|_| DbFault::Corrupt {
            column: "request_json",
        })?;
        let kind = match no.kind {
            MoveNoKind::Email => NoKind::Email,
            MoveNoKind::Text => NoKind::Text,
        };
        kept.push(KeptNo {
            kind,
            about: no.about.clone(),
            request_json,
            at: no.at,
        });
    }
    Ok(kept)
}

/// The noes as the new side receives them, with each original request.
pub fn given_over(noes: &[KeptNo]) -> Result<MoveGivenOver, DbFault> {
    let noes = noes
        .iter()
        .map(|no| {
            let stored = StoredNo::read(&no.request_json)?;
            let request = serde_json::to_value(&stored.action).map_err(|_| DbFault::Corrupt {
                column: "request_json",
            })?;
            Ok(MoveNo {
                kind: match no.kind {
                    NoKind::Email => MoveNoKind::Email,
                    NoKind::Text => MoveNoKind::Text,
                },
                about: no.about.clone(),
                request,
                at: no.at,
            })
        })
        .collect::<Result<Vec<_>, DbFault>>()?;
    Ok(MoveGivenOver { noes })
}

/// Carries each no out through the functions that the requests use. Doing it twice does no harm.
pub fn carry_out(
    repos: &dyn Repos,
    noes: &[KeptNo],
    (by, at): (&Actor, Timestamp),
) -> Result<(), DbFault> {
    for no in noes {
        match no.kind {
            NoKind::Email => {
                let person: Id<Person> = no
                    .about
                    .parse()
                    .map_err(|_| DbFault::Corrupt { column: "about" })?;
                consents::stop(&person, (by, at), repos)?;
            }
            NoKind::Text => {
                let phone: Phone = no
                    .about
                    .parse()
                    .map_err(|_| DbFault::Corrupt { column: "about" })?;
                stop_texts(&phone, repos, (by, at))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept_at(at: &str) -> KeptNo {
        KeptNo {
            kind: NoKind::Email,
            about: "per_00000000010000000000000000".to_owned(),
            request_json: "{}".to_owned(),
            at: at.parse().unwrap(),
        }
    }

    #[test]
    fn a_no_given_over_waits_for_live_and_a_later_one_is_forwarded() {
        let given = "2027-01-05T14:00:00Z".parse().unwrap();
        assert!(is_for_forward(&kept_at("2027-01-05T13:59:59Z"), None));
        assert!(!is_for_forward(
            &kept_at("2027-01-05T13:59:59Z"),
            Some(given)
        ));
        assert!(!is_for_forward(
            &kept_at("2027-01-05T14:00:00Z"),
            Some(given)
        ));
        assert!(is_for_forward(
            &kept_at("2027-01-05T14:00:01Z"),
            Some(given)
        ));
    }
}
