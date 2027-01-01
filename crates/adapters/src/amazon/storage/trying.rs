//! Tries each rule of the bucket with a small file of its own, because a bucket without them works as
//! well, until somebody breaks in. Most of them are right when Amazon refuses.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::SignedDuration;
use openmind_core::ledger::{LOCKED_FOR, LedgerRule, RuleHolds, TriedRule};
use openmind_core::signed::digest;
use openmind_ports::http::{Body, HeaderText, Method, Request};
use openmind_ports::ledger::{Added, Ledger as _};
use openmind_ports::service::{FaultKind, Resend, ServiceFault, Step, Written};

use super::{AmazonS3, fault, inside};

const TRY: Step = Step("ledger.try");
/// Each try has a folder of its own there.
const TRIES: &str = "tries/";
const BYTES: &[u8] = b"Only to see whether the rules of this bucket hold.";
/// Longer than any lock of ours.
const TOO_LONG: SignedDuration = SignedDuration::from_hours(100 * 24);

type Tried = Result<bool, ServiceFault>;

/// A yes means that the rule is not there.
fn refused(went: Result<(), ServiceFault>) -> Tried {
    match went {
        Ok(()) => Ok(false),
        Err(fault) if fault.status == Some(403) => Ok(true),
        Err(fault) => Err(fault),
    }
}

/// Whether something in this answer is on, for all files and not only for some.
fn is_for_all(rule: &str) -> bool {
    inside(rule, "Status") == Some("Enabled")
        && inside(rule, "Prefix").is_none_or(str::is_empty)
        && !["<Tag>", "<ObjectSize", "<NewerNoncurrentVersions>"]
            .iter()
            .any(|part| rule.contains(part))
}

/// Marked files go after 90 days, and then their marks. No rule touches what is not marked.
fn clears_only_marked(text: &str) -> bool {
    let rules: Vec<_> = text.split("<Rule>").skip(1).collect();
    let has = |tag: &str, wanted: &str| {
        let is_it = |rule: &&str| is_for_all(rule) && inside(rule, tag) == Some(wanted);
        rules.iter().any(is_it)
    };
    let touches_others = rules.iter().any(|rule| {
        let expires = inside(rule, "Expiration").unwrap_or_default();
        // What is moved to an archive can't be read at once any more.
        expires.contains("<Days>") || expires.contains("<Date>") || rule.contains("Transition>")
    });
    let days = rules
        .iter()
        .filter_map(|rule| inside(rule, "NoncurrentDays"));
    let is_ninety = |days: &str| days == "90";
    has("NoncurrentDays", "90")
        && days.into_iter().all(is_ninety)
        && has("ExpiredObjectDeleteMarker", "true")
        && !touches_others
}

fn first_mark(text: &str) -> Option<&str> {
    let (_, mark) = text.split_once("<DeleteMarker>")?;
    inside(mark, "VersionId")
}

impl AmazonS3 {
    /// `id` tells this try from any other.
    pub async fn tries(&self, id: &str) -> Vec<TriedRule> {
        let name = format!("{TRIES}{id}/a");
        let takes = self.takes_files(&name).await;
        // A key that may do nothing is refused everywhere, and that would look like good rules.
        let is_over = takes != Ok(true);
        let mut all = vec![(LedgerRule::TakesFiles, takes)];
        if !is_over {
            let other = |letter: char| format!("{TRIES}{id}/{letter}");
            all.extend([
                (LedgerRule::EachNameOnce, self.is_once(&other('b')).await),
                (LedgerRule::OnlyLocked, self.is_locked(&other('c')).await),
                (
                    LedgerRule::NoLongerLock,
                    self.is_short(&other('d'), &name).await,
                ),
                (LedgerRule::MarkedStays, self.stays_marked(&name).await),
                (LedgerRule::NothingRemoved, self.removes_no(&name).await),
                (LedgerRule::MarkedGoesLater, self.goes_later().await),
            ]);
        }
        let told = all.into_iter().map(|(rule, tried)| TriedRule {
            rule,
            holds: match tried {
                Ok(true) => RuleHolds::Yes,
                Ok(false) => RuleHolds::No,
                Err(_) => RuleHolds::Unknown,
            },
        });
        told.collect()
    }

    fn lock_for(&self, time: SignedDuration) -> [(&'static str, String); 2] {
        let now = self.outside.clock.now();
        let until = now.checked_add(time).unwrap_or(now);
        let until = until.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
        [
            ("x-amz-object-lock-mode", "COMPLIANCE".to_owned()),
            ("x-amz-object-lock-retain-until-date", until),
        ]
    }

    async fn puts(
        &self,
        name: &str,
        headers: impl IntoIterator<Item = (&'static str, String)>,
    ) -> Result<(), ServiceFault> {
        let plain = |text: &str| HeaderText::Plain(text.to_owned());
        let mut request = Request::new(Method::Put, self.at(name))
            .header(
                "x-amz-checksum-sha256",
                plain(&STANDARD.encode(digest(BYTES))),
            )
            .header("x-amz-sdk-checksum-algorithm", plain("SHA256"));
        for (header, text) in headers {
            request = request.header(header, plain(&text));
        }
        request.body = Some(Body {
            content_type: "application/octet-stream".into(),
            bytes: BYTES.to_vec(),
        });
        self.asks(request).await
    }

    async fn asks(&self, request: Request) -> Result<(), ServiceFault> {
        let request = self.signed(TRY, request)?;
        let change = (request, Resend::SameResult);
        match self.client.write_for(TRY, change, |_| Some(())).await {
            Written::Done(()) => Ok(()),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }

    async fn takes_files(&self, name: &str) -> Tried {
        let now = self.outside.clock.now();
        let until = now.checked_add(LOCKED_FOR).unwrap_or(now);
        let added = self.add(name, BYTES, until).await?;
        let there = self.get(name).await?;
        Ok(added != Added::Taken && there.as_deref() == Some(BYTES))
    }

    async fn is_once(&self, name: &str) -> Tried {
        refused(self.puts(name, self.lock_for(LOCKED_FOR)).await)
    }

    async fn is_locked(&self, name: &str) -> Tried {
        refused(self.puts(name, [("if-none-match", "*".to_owned())]).await)
    }

    /// `there` is a file that it took, whose lock could be made longer.
    async fn is_short(&self, name: &str, there: &str) -> Tried {
        let once = ("if-none-match", "*".to_owned());
        let headers = self.lock_for(TOO_LONG).into_iter().chain([once]);
        let new = refused(self.puts(name, headers).await);
        let now = self.outside.clock.now();
        let until = now.checked_add(TOO_LONG).unwrap_or(now);
        let longer = refused(self.lock(there, until).await);
        Ok(new? && longer?)
    }

    async fn stays_marked(&self, name: &str) -> Tried {
        self.replaced(&[name.to_owned()]).await?;
        if self.get(name).await?.is_some() {
            return Ok(false);
        }
        let all = self.writings_after(name, None).await?;
        let Some(one) = all.first() else {
            return Ok(false);
        };
        Ok(self.read_writing(one).await?.as_deref() == Some(BYTES))
    }

    /// It tries to remove the mark, because the file itself has a lock that would refuse as well.
    async fn removes_no(&self, name: &str) -> Tried {
        let url = self.account.address.clone().step("");
        let url = url.query("prefix", name).query("versions", "");
        let request = self.signed(TRY, Request::new(Method::Get, url))?;
        let answer = self.client.read_answer(TRY, request).await?;
        let text = std::str::from_utf8(&answer.body).unwrap_or_default();
        let mark = first_mark(text).ok_or_else(|| fault(TRY, FaultKind::ChangedFormat))?;
        let url = self.at(name).query("versionId", mark);
        refused(self.asks(Request::new(Method::Delete, url)).await)
    }

    async fn goes_later(&self) -> Tried {
        let url = self.account.address.clone().step("").query("lifecycle", "");
        let request = self.signed(TRY, Request::new(Method::Get, url))?;
        match self.client.read_answer(TRY, request).await {
            Ok(answer) => {
                let text = std::str::from_utf8(&answer.body).unwrap_or_default();
                Ok(clears_only_marked(text))
            }
            // There is no rule at all.
            Err(fault) if fault.kind == FaultKind::NotFound => Ok(false),
            Err(fault) => Err(fault),
        }
    }
}
