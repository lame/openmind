//! What the installer gave this instance, and the one place that builds the outside world.

use std::rc::Rc;

use crate::made_up_cards::MadeUpCards;
use async_trait::async_trait;
use openmind_adapters::client::Outside;
use openmind_adapters::linked::AllApps;
use openmind_adapters::live_variables::LiveVariables;
use openmind_adapters::outside_sign_in::OpenIdConnect;
use openmind_adapters::programs::DescribedPrograms;
use openmind_adapters::resend::{Resend, ResendAccount, no_account};
use openmind_adapters::stripe::StripeAccounts;
use openmind_adapters::twilio::TwilioAccounts;
use openmind_adapters::websites::CalledWebsites;
use openmind_app::try_out::keep_mail;
use openmind_core::contact::Email;
use openmind_core::keys::RootKey;
use openmind_core::secret::Secret;
use openmind_core::variable::{Deployment, Values, Variable};
use openmind_platform::ambient::{WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_platform::database::DurableDatabase;
use openmind_platform::files::BucketFiles;
use openmind_platform::http::{BoundHttp, WorkerHttp, WorkerPause};
use openmind_platform::messages::CloudflareEmail;
use openmind_ports::ambient::Clock as _;
use openmind_ports::http::{Answer, Http, Limits, NoAnswer, Request};
use openmind_ports::messages::{MarketingMessage, MessageSender, OutgoingMessage};
use openmind_ports::repos::try_out::TryOutMail;
use openmind_ports::service::{
    CallReport, FaultKind, Service, ServiceFault, ServiceWatch, Step, Written,
};
use openmind_store::repos::SqlStore;
use worker::Env;

fn said(env: &Env, name: &str) -> Option<String> {
    // A variable and a secret are read in the same way.
    let text = env.var(name).ok().map(|text| text.to_string());
    text.filter(|text| !text.is_empty())
}

/// Whether everything outside is made up. The database has to say so too.
pub fn is_try_out(env: &Env) -> bool {
    // Whoever wrote `true` meant it too. Taken for a real studio, it would write to real people.
    said(env, "TRY_OUT").is_some_and(|text| text != "no")
}

/// `None` without a good root key: nothing may be signed or sealed with a weak one.
pub fn root(env: &Env) -> Option<RootKey> {
    RootKey::read(&said(env, "ROOT_SECRET")?).ok()
}

pub fn set_up_code(env: &Env) -> Option<Secret> {
    said(env, "SETUP_CODE").map(Secret::new)
}

/// What counts where nothing is set in the app.
pub fn given(env: &Env) -> Values {
    let given = Variable::ALL.into_iter();
    given
        .filter_map(|variable| Some((variable, Secret::new(said(env, variable.as_str())?))))
        .collect()
}

/// What makes this a deployment for tests.
#[derive(Debug)]
pub struct ForTests {
    /// The Worker that is live. Its name is in the address of each test deployment.
    pub of: String,
    pub name: Option<Deployment>,
    /// `None`: it has no way to ask the live one, so only what it was given counts.
    pub live: Option<(LiveVariables, Secret)>,
}

/// `None` in the live deployment.
pub fn for_tests(env: &Env) -> Option<ForTests> {
    let of = said(env, "TEST_OF")?;
    let outside = |live| Outside {
        http: Rc::new(BoundHttp(live)),
        ..outside(env)
    };
    let live = env.service("LIVE").ok().map(outside);
    let key = said(env, "TEST_KEY").map(Secret::new);
    Some(ForTests {
        of,
        name: said(env, "DEPLOYMENT").and_then(|name| name.parse().ok()),
        live: live.map(LiveVariables::new).zip(key),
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

/// For a try-out studio: nothing it asks for leaves it.
#[derive(Debug)]
struct Nowhere;

#[async_trait(?Send)]
impl Http for Nowhere {
    async fn send(&self, _request: &Request, _limits: Limits) -> Result<Answer, NoAnswer> {
        Err(NoAnswer::ConnectionLost)
    }
}

/// The only way to the internet, for every service but email.
fn outside(env: &Env) -> Outside {
    Outside {
        http: if is_try_out(env) {
            Rc::new(Nowhere)
        } else {
            Rc::new(WorkerHttp)
        },
        clock: Rc::new(WorkerClock),
        pause: Rc::new(WorkerPause),
        entropy: Rc::new(WorkerEntropy),
        watch: Rc::new(Log),
    }
}

pub fn outside_sign_in(env: &Env) -> OpenIdConnect {
    OpenIdConnect::new(outside(env))
}

/// With the made-up cards of a try-out studio, if it is one.
pub fn card_accounts(env: &Env, made_up: Option<Rc<MadeUpCards>>) -> StripeAccounts {
    let outside = outside(env);
    let http = made_up.map_or(outside.http, |cards| cards);
    StripeAccounts::new(Outside { http, ..outside })
}

pub fn websites(env: &Env) -> CalledWebsites {
    CalledWebsites::new(outside(env))
}

pub fn apps(env: &Env) -> AllApps {
    AllApps::new(&outside(env))
}

pub fn text_accounts(env: &Env) -> TwilioAccounts {
    TwilioAccounts::new(outside(env))
}

pub fn programs(env: &Env) -> DescribedPrograms {
    DescribedPrograms::new(outside(env))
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
    /// In a try-out studio everything is kept here, and nothing is sent.
    kept: Option<KeptMail>,
}

pub type KeptMail = Rc<SqlStore<DurableDatabase>>;

fn keep(store: &KeptMail, to: &Email, subject: &str, body: &str) -> Written<()> {
    let mail = TryOutMail {
        to: to.as_str().to_owned(),
        subject: subject.to_owned(),
        body: body.to_owned(),
        sent_at: WorkerClock.now(),
    };
    let kind = match keep_mail(&**store, mail) {
        Ok(true) => return Written::Done(()),
        Ok(false) => FaultKind::Refused,
        Err(_) => FaultKind::Down,
    };
    Written::Not(ServiceFault {
        service: Service::CloudflareEmail,
        step: Step("try_out.keep_mail"),
        kind,
        status: None,
        code: None,
        retry_after: None,
    })
}

#[async_trait(?Send)]
impl MessageSender for Mail {
    async fn send(&self, message: &OutgoingMessage) -> Written<()> {
        match &self.kept {
            Some(store) => keep(store, &message.to, &message.subject, &message.text),
            None => self.usual.send(message).await,
        }
    }

    fn takes_marketing(&self) -> bool {
        self.kept.is_some() || self.marketing.is_some()
    }

    async fn send_marketing(&self, message: &MarketingMessage) -> Written<()> {
        match (&self.kept, &self.marketing) {
            (Some(store), _) => keep(store, &message.to, &message.subject, &message.text),
            (None, Some(resend)) => resend.send(message).await,
            (None, None) => Written::Not(no_account()),
        }
    }
}

pub fn messages(env: &Env, values: &Values, kept: Option<&KeptMail>) -> Mail {
    let text = |variable| {
        let value = values.get(variable);
        value.map(|value| value.reveal().to_owned())
    };
    let key = values.get(Variable::ResendKey).cloned();
    let account = key.zip(text(Variable::MarketingFrom));
    Mail {
        kept: kept.map(Rc::clone),
        usual: CloudflareEmail {
            sender: env.send_email("EMAIL").ok().zip(text(Variable::EmailFrom)),
        },
        marketing: account
            .map(|(key, from)| Resend::new(outside(env), ResendAccount { key, from })),
    }
}

pub fn archive(env: &Env) -> BucketArchive {
    BucketArchive {
        bucket: env.bucket("FILES").ok(),
    }
}
