//! What the installer gave this instance, and the one place that builds the outside world.

use std::rc::Rc;

use openmind_adapters::client::Outside;
use openmind_adapters::outside_sign_in::OpenIdConnect;
use openmind_adapters::programs::DescribedPrograms;
use openmind_adapters::stripe::StripeAccounts;
use openmind_app::action::Secrets;
use openmind_core::keys::RootKey;
use openmind_core::secret::Secret;
use openmind_platform::ambient::{WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_platform::files::BucketFiles;
use openmind_platform::http::{WorkerHttp, WorkerPause};
use openmind_platform::messages::CloudflareEmail;
use openmind_ports::service::{CallReport, ServiceWatch};
use worker::Env;

/// `None` without a good root key: nothing may be signed or sealed with a weak one.
pub fn secrets(env: &Env) -> Option<Secrets> {
    let secret = |name| env.secret(name).ok().map(|secret| secret.to_string());
    Some(Secrets {
        root: RootKey::read(&secret("ROOT_SECRET")?).ok()?,
        set_up_code: secret("SETUP_CODE").map(Secret::new),
    })
}

/// Writes down each call that went wrong. Nothing in a report is private.
#[derive(Debug)]
struct Log;

impl ServiceWatch for Log {
    fn saw(&self, report: CallReport) {
        if report.fault.is_some() {
            worker::console_warn!("{report:?}");
        }
    }
}

fn outside() -> Outside {
    Outside {
        http: Rc::new(WorkerHttp),
        clock: Rc::new(WorkerClock),
        pause: Rc::new(WorkerPause),
        entropy: Rc::new(WorkerEntropy),
        watch: Rc::new(Log),
    }
}

pub fn outside_sign_in() -> OpenIdConnect {
    OpenIdConnect::new(outside())
}

pub fn card_accounts() -> StripeAccounts {
    StripeAccounts::new(outside())
}

pub fn programs() -> DescribedPrograms {
    DescribedPrograms::new(outside())
}

/// Pictures need the bucket. Everything else works without it.
pub fn files(env: &Env) -> BucketFiles {
    BucketFiles(env.bucket("FILES").ok())
}

pub fn messages(env: &Env) -> CloudflareEmail {
    let service = env.send_email("EMAIL").ok();
    let from = env.var("EMAIL_FROM").ok().map(|from| from.to_string());
    CloudflareEmail {
        sender: service.zip(from.filter(|from| !from.is_empty())),
    }
}

pub fn archive(env: &Env) -> BucketArchive {
    BucketArchive {
        bucket: env.bucket("FILES").ok(),
    }
}
