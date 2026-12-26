//! What the installer gave this instance, and the one place that builds the outside world.

use std::rc::Rc;

use async_trait::async_trait;
use openmind_adapters::client::Outside;
use openmind_adapters::linked::AllApps;
use openmind_adapters::outside_sign_in::OpenIdConnect;
use openmind_adapters::programs::DescribedPrograms;
use openmind_adapters::resend::{Resend, ResendAccount, no_account};
use openmind_adapters::stripe::StripeAccounts;
use openmind_app::action::Secrets;
use openmind_core::keys::RootKey;
use openmind_core::linked::Registration;
use openmind_core::secret::Secret;
use openmind_platform::ambient::{WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_platform::files::BucketFiles;
use openmind_platform::http::{WorkerHttp, WorkerPause};
use openmind_platform::messages::CloudflareEmail;
use openmind_ports::messages::{MarketingMessage, MessageSender, OutgoingMessage};
use openmind_ports::service::{CallReport, ServiceWatch, Written};
use worker::Env;

/// `None` without a good root key: nothing may be signed or sealed with a weak one.
pub fn secrets(env: &Env) -> Option<Secrets> {
    let secret = |name| env.secret(name).ok().map(|secret| secret.to_string());
    Some(Secrets {
        root: RootKey::read(&secret("ROOT_SECRET")?).ok()?,
        set_up_code: secret("SETUP_CODE").map(Secret::new),
        google_app: env
            .var("GOOGLE_APP_ID")
            .ok()
            .map(|id| id.to_string())
            .zip(secret("GOOGLE_APP_SECRET").map(Secret::new))
            .map(|(id, secret)| Registration { id, secret }),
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

pub fn apps() -> AllApps {
    AllApps::new(&outside())
}

pub fn programs() -> DescribedPrograms {
    DescribedPrograms::new(outside())
}

/// Pictures need the bucket. Everything else works without it.
pub fn files(env: &Env) -> BucketFiles {
    BucketFiles(env.bucket("FILES").ok())
}

/// What people asked for goes one way, and news and offers another, if there is one. So if someone
/// calls an offer spam, a code to sign in with still arrives.
#[derive(Debug)]
pub struct Mail {
    usual: CloudflareEmail,
    marketing: Option<Resend>,
}

#[async_trait(?Send)]
impl MessageSender for Mail {
    async fn send(&self, message: &OutgoingMessage) -> Written<()> {
        self.usual.send(message).await
    }

    fn takes_marketing(&self) -> bool {
        self.marketing.is_some()
    }

    async fn send_marketing(&self, message: &MarketingMessage) -> Written<()> {
        match &self.marketing {
            Some(resend) => resend.send(message).await,
            None => Written::Not(no_account()),
        }
    }
}

pub fn messages(env: &Env) -> Mail {
    let said = |name| {
        let text = env.var(name).ok().map(|text| text.to_string());
        text.filter(|text| !text.is_empty())
    };
    let key = env.secret("RESEND_KEY").ok().map(|key| key.to_string());
    let key = key.filter(|key| !key.is_empty()).map(Secret::new);
    let account = key.zip(said("MARKETING_FROM"));
    Mail {
        usual: CloudflareEmail {
            sender: env.send_email("EMAIL").ok().zip(said("EMAIL_FROM")),
        },
        marketing: account.map(|(key, from)| Resend::new(outside(), ResendAccount { key, from })),
    }
}

pub fn archive(env: &Env) -> BucketArchive {
    BucketArchive {
        bucket: env.bucket("FILES").ok(),
    }
}
