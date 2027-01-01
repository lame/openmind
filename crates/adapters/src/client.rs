//! The one place that calls out. It decides what may be sent again, what a status means, and when
//! to say "maybe".

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp, fmt::rfc2822};
use openmind_ports::ambient::{Clock, Entropy};
use openmind_ports::http::{Answer, HeaderText, Http, Limits, NoAnswer, Pause, Request};
use openmind_ports::service::{
    CallReport, FaultKind, IdempotencyKey, Resend, SafeCode, Service, ServiceFault, ServiceWatch,
    Step, Written,
};
use serde::de::DeserializeOwned;

/// What an adapter says about its provider, once.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub service: Service,
    /// For one try.
    pub try_deadline: SignedDuration,
    /// For all tries together, with the waits between them.
    pub total_deadline: SignedDuration,
    pub tries: u8,
    pub max_answer_bytes: usize,
    /// The header that carries an [`IdempotencyKey`].
    pub key_header: &'static str,
    pub read_kind: fn(&Answer) -> FaultKind,
    /// Finds the provider's own error code, and nothing else.
    pub read_code: fn(&Answer) -> Option<SafeCode>,
}

impl Profile {
    pub fn of(service: Service) -> Self {
        Self {
            service,
            try_deadline: SignedDuration::from_secs(10),
            total_deadline: SignedDuration::from_secs(25),
            tries: 3,
            max_answer_bytes: 2_000_000,
            key_header: "idempotency-key",
            read_kind: |answer| kind_of(answer.status),
            read_code: |_| None,
        }
    }
}

/// What a status means, unless a provider uses it in its own way.
pub fn kind_of(status: u16) -> FaultKind {
    match status {
        401 | 403 => FaultKind::SignIn,
        404 => FaultKind::NotFound,
        429 => FaultKind::RateLimited,
        408 | 500..=599 => FaultKind::Down,
        400..=499 => FaultKind::Refused,
        // A redirect, or something that is no status at all.
        _ => FaultKind::ChangedFormat,
    }
}

/// The parts of the world the client needs.
#[derive(Clone)]
pub struct Outside {
    pub http: Rc<dyn Http>,
    pub clock: Rc<dyn Clock>,
    pub pause: Rc<dyn Pause>,
    pub entropy: Rc<dyn Entropy>,
    pub watch: Rc<dyn ServiceWatch>,
}

impl std::fmt::Debug for Outside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Outside")
    }
}

#[derive(Clone, Debug)]
pub struct ServiceClient {
    outside: Outside,
    profile: Profile,
}

/// The longest wait for which a request is held open. A longer one is left to the effect runner.
const LONGEST_WAIT: SignedDuration = SignedDuration::from_secs(30);
const FIRST_WAIT_MS: u64 = 250;

/// When to try again.
#[derive(Clone, Copy)]
struct Again {
    most: u8,
    /// Also when an answer was lost.
    when_lost: bool,
}

/// How the tries of one call went.
struct Tried {
    last: Result<Answer, ServiceFault>,
    /// Whether an earlier or the last try may have reached the provider without our knowing.
    unsure: bool,
    tries: u8,
}

impl Again {
    fn may(self, tries: u8, fault: &ServiceFault) -> bool {
        tries < self.most && (self.when_lost || fault.kind == FaultKind::RateLimited)
    }
}

impl ServiceClient {
    pub fn new(outside: Outside, profile: Profile) -> Self {
        Self { outside, profile }
    }

    pub fn now(&self) -> Timestamp {
        self.outside.clock.now()
    }

    /// Asks. It may ask again when the provider is down or busy.
    pub async fn read<T: DeserializeOwned>(
        &self,
        step: Step,
        request: Request,
    ) -> Result<T, ServiceFault> {
        self.read_with(step, request, |_, value| Ok(value)).await
    }

    /// The same, where what the answer says may still be a fault. It is told to the watch as one.
    pub async fn read_with<T: DeserializeOwned, U>(
        &self,
        step: Step,
        request: Request,
        read: impl Fn(&Answer, T) -> Result<U, ServiceFault>,
    ) -> Result<U, ServiceFault> {
        let start = self.outside.clock.now();
        let outcome = self.try_up_to(self.any(), step, &request).await;
        let result = outcome.last.and_then(|answer| {
            let value = self.parse(step, &answer)?;
            read(&answer, value)
        });
        self.tell(step, start, outcome.tries, result.as_ref().err());
        result
    }

    /// The same, where the answer is bytes or headers of its own.
    pub async fn read_answer(&self, step: Step, request: Request) -> Result<Answer, ServiceFault> {
        let start = self.outside.clock.now();
        let outcome = self.try_up_to(self.any(), step, &request).await;
        let result = outcome.last;
        self.tell(step, start, outcome.tries, result.as_ref().err());
        result
    }

    /// The same, where it only matters that there was a good answer.
    pub async fn knock(&self, step: Step, request: Request) -> Result<(), ServiceFault> {
        let start = self.outside.clock.now();
        let outcome = self.try_up_to(self.any(), step, &request).await;
        let result = outcome.last.map(|_| ());
        self.tell(step, start, outcome.tries, result.as_ref().err());
        result
    }

    /// Changes something. Only a write that is safe to repeat is ever sent twice.
    pub async fn write<T: DeserializeOwned>(
        &self,
        step: Step,
        request: Request,
        resend: Resend,
    ) -> Written<T> {
        let read = |answer: Answer| self.parse(step, &answer);
        self.write_and_read(step, (request, resend), read).await
    }

    /// The same, where what matters stands in the headers of the answer. `None` from `read`: it is not
    /// what we know.
    pub async fn write_for<T>(
        &self,
        step: Step,
        change: (Request, Resend),
        read: impl Fn(&Answer) -> Option<T>,
    ) -> Written<T> {
        let read = |answer: Answer| {
            read(&answer).ok_or_else(|| ServiceFault {
                status: Some(answer.status),
                ..self.fault(step, FaultKind::ChangedFormat)
            })
        };
        self.write_and_read(step, change, read).await
    }

    async fn write_and_read<T>(
        &self,
        step: Step,
        (request, resend): (Request, Resend),
        read: impl Fn(Answer) -> Result<T, ServiceFault>,
    ) -> Written<T> {
        let start = self.outside.clock.now();
        let (request, again) = self.for_resend(request, resend);
        let outcome = self.try_up_to(again, step, &request).await;
        let result = outcome.last.and_then(read);
        self.tell(step, start, outcome.tries, result.as_ref().err());
        match result {
            Ok(value) => Written::Done(value),
            // An answer we cannot read may well mean "done".
            Err(fault) if outcome.unsure || fault.kind == FaultKind::ChangedFormat => {
                Written::Maybe(fault)
            }
            Err(fault) => Written::Not(fault),
        }
    }

    fn any(&self) -> Again {
        Again {
            most: self.profile.tries,
            when_lost: true,
        }
    }

    fn for_resend(&self, request: Request, resend: Resend) -> (Request, Again) {
        let any = self.any();
        match resend {
            Resend::WithKey(IdempotencyKey(key)) => {
                let key = HeaderText::Plain(key);
                (request.header(self.profile.key_header, key), any)
            }
            Resend::SameResult => (request, any),
            Resend::Never => (request, Again { most: 1, ..any }),
            Resend::OnlyIfBusy => {
                let when_lost = false;
                (request, Again { when_lost, ..any })
            }
        }
    }

    async fn try_up_to(&self, again: Again, step: Step, request: &Request) -> Tried {
        let end = later(self.outside.clock.now(), self.profile.total_deadline);
        let mut unsure = false;
        let mut tries = 0_u8;
        loop {
            tries = tries.saturating_add(1);
            let mut last = self.try_once(step, request, end).await;
            if let Err(fault) = &mut last
                && tries > 1
                && fault.is_old()
            {
                // It is the fault of a moment ago, so it does tell how the provider is now.
                fault.code = None;
            }
            unsure |= matches!(&last, Err(fault) if fault.kind == FaultKind::Down);
            let wait = match &last {
                Err(fault) if again.may(tries, fault) => self.wait_before_next(fault, tries, end),
                Ok(_) | Err(_) => None,
            };
            let Some(wait) = wait else {
                return Tried {
                    last,
                    unsure,
                    tries,
                };
            };
            self.outside.pause.pause(wait).await;
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "this is the one place that calls out"
    )]
    async fn try_once(
        &self,
        step: Step,
        request: &Request,
        end: Timestamp,
    ) -> Result<Answer, ServiceFault> {
        let left = end.duration_since(self.outside.clock.now());
        let limits = Limits {
            deadline: left.min(self.profile.try_deadline),
            max_bytes: self.profile.max_answer_bytes,
        };
        let answer = self.outside.http.send(request, limits).await;
        match answer {
            Ok(answer) if (200..300).contains(&answer.status) => Ok(answer),
            Ok(answer) => Err(self.refusal(step, &answer)),
            Err(NoAnswer::TimedOut | NoAnswer::ConnectionLost) => {
                Err(self.fault(step, FaultKind::Down))
            }
            Err(NoAnswer::TooLarge { status }) if (200..300).contains(&status) => {
                Err(ServiceFault {
                    status: Some(status),
                    ..self.fault(step, FaultKind::ChangedFormat)
                })
            }
            Err(NoAnswer::TooLarge { status }) => {
                let answer = Answer {
                    status,
                    headers: Vec::new(),
                    body: Vec::new(),
                };
                Err(self.refusal(step, &answer))
            }
        }
    }

    fn fault(&self, step: Step, kind: FaultKind) -> ServiceFault {
        ServiceFault {
            service: self.profile.service,
            step,
            kind,
            status: None,
            code: None,
            retry_after: None,
        }
    }

    fn refusal(&self, step: Step, answer: &Answer) -> ServiceFault {
        ServiceFault {
            status: Some(answer.status),
            code: (self.profile.read_code)(answer),
            retry_after: answer
                .header("retry-after")
                .and_then(|text| retry_after(text, self.outside.clock.now())),
            ..self.fault(step, (self.profile.read_kind)(answer))
        }
    }

    /// How long to wait before the next try, or nothing when there should be none.
    fn wait_before_next(
        &self,
        fault: &ServiceFault,
        tries: u8,
        end: Timestamp,
    ) -> Option<SignedDuration> {
        if fault.is_old() || !matches!(fault.kind, FaultKind::Down | FaultKind::RateLimited) {
            return None;
        }
        let wait = self
            .jitter(tries)
            .max(fault.retry_after.unwrap_or(SignedDuration::ZERO));
        let in_time = later(self.outside.clock.now(), wait) < end;
        (wait <= LONGEST_WAIT && in_time).then_some(wait)
    }

    /// Any time up to a limit that doubles with each try, so that many callers do not come back
    /// at the same moment.
    fn jitter(&self, tries: u8) -> SignedDuration {
        let doublings = u32::from(tries.saturating_sub(1)).min(10);
        let most = FIRST_WAIT_MS.saturating_mul(1 << doublings);
        let mut random = [0_u8; 8];
        self.outside.entropy.fill(&mut random);
        let wait = u64::from_le_bytes(random)
            .checked_rem(most.saturating_add(1))
            .unwrap_or(0);
        SignedDuration::from_millis(i64::try_from(wait).unwrap_or(0))
    }

    fn parse<T: DeserializeOwned>(&self, step: Step, answer: &Answer) -> Result<T, ServiceFault> {
        let body: &[u8] = if answer.body.is_empty() {
            b"null"
        } else {
            &answer.body
        };
        serde_json::from_slice(body).map_err(|_| ServiceFault {
            status: Some(answer.status),
            ..self.fault(step, FaultKind::ChangedFormat)
        })
    }

    fn tell(&self, step: Step, start: Timestamp, tries: u8, fault: Option<&ServiceFault>) {
        self.outside.watch.saw(CallReport {
            service: self.profile.service,
            step,
            fault: fault.map(|fault| fault.kind),
            took: self.outside.clock.now().duration_since(start),
            tries,
        });
    }
}

fn later(at: Timestamp, time: SignedDuration) -> Timestamp {
    at.saturating_add(time).unwrap_or(Timestamp::MAX)
}

/// Seconds, or a date (RFC 9110, 10.2.3).
fn retry_after(text: &str, now: Timestamp) -> Option<SignedDuration> {
    let seconds = text.parse::<u32>().ok();
    seconds
        .map(|seconds| SignedDuration::from_secs(i64::from(seconds)))
        .or_else(|| {
            let at = rfc2822::parse(text).ok()?.timestamp();
            Some(at.duration_since(now).max(SignedDuration::ZERO))
        })
}

#[cfg(test)]
mod tests;
