//! What the installer gave this instance, and the one place that builds the outside world.

use std::rc::Rc;

use crate::made_up_cards::NowOrLater;
use crate::records::Records;
use async_trait::async_trait;
use openmind_adapters::amazon::news::Topic;
use openmind_adapters::amazon::storage::{AmazonS3, StorageAccount};
use openmind_adapters::amazon::{self, AmazonAccount, AmazonSes};
use openmind_adapters::client::Outside;
use openmind_adapters::linked::AllApps;
use openmind_adapters::live_variables::LiveVariables;
use openmind_adapters::move_side::MoveSide;
use openmind_adapters::old_systems::AllOldSystems;
use openmind_adapters::outside_sign_in::OpenIdConnect;
use openmind_adapters::programs::DescribedPrograms;
use openmind_adapters::realtime::RealtimeHosts;
use openmind_adapters::resend::{Resend, ResendAccount, no_account};
use openmind_adapters::stream::StreamHosts;
use openmind_adapters::stripe::StripeAccounts;
use openmind_adapters::turnstile::Turnstile;
use openmind_adapters::twilio::TwilioAccounts;
use openmind_adapters::websites::CalledWebsites;
use openmind_app::try_out::keep_mail;
use openmind_contract::upkeep::LedgerTo;
use openmind_core::contact::Email;
use openmind_core::keys::RootKey;
use openmind_core::secret::Secret;
use openmind_core::variable::{Deployment, Values, Variable};
use openmind_made_up::robots::MadeUpRobots;
use openmind_platform::ambient::{WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_platform::files::BucketFiles;
use openmind_platform::http::{BoundHttp, WorkerHttp, WorkerPause};
use openmind_platform::messages::CloudflareEmail;
use openmind_platform::recording::note;
use openmind_ports::ambient::Clock as _;
use openmind_ports::http::{Answer, Http, Limits, NoAnswer, Request};
use openmind_ports::messages::{MarketingMessage, MessageSender, OutgoingMessage};
use openmind_ports::repos::try_out::TryOutMail;
use openmind_ports::robots::RobotChecks;
use openmind_ports::service::{
    CallReport, FaultKind, Service, ServiceFault, ServiceWatch, Step, Written,
};
use worker::Env;

pub fn said(env: &Env, name: &str) -> Option<String> {
    // A variable and a secret are read in the same way.
    let text = env.var(name).ok().map(|text| text.to_string());
    text.filter(|text| !text.is_empty())
}

/// The regions that Cloudflare knows. `deploy/src/near.ts` has them too.
const REGIONS: [&str; 11] = [
    "enam", "wnam", "sam", "weur", "eeur", "apac", "apac-ne", "apac-se", "oc", "afr", "me",
];

/// Where the one object is made. It counts only for the very first request, and nobody can move the
/// object later. Without it, whoever opens the address first decides, and that may be a stranger's
/// program on another continent. So a region that is there and not understood is an error, also an
/// empty one, and nothing is made before it is right. `None` is an instance from before there was one.
pub fn near(env: &Env) -> Result<Option<&'static str>, NoSuchRegion> {
    match env.var("NEAR") {
        Ok(wanted) => region(&wanted.to_string()).map(Some),
        Err(_) => Ok(None),
    }
}

#[derive(Debug)]
pub struct NoSuchRegion;

/// A person typed it into a form at Cloudflare.
fn region(wanted: &str) -> Result<&'static str, NoSuchRegion> {
    let wanted = wanted.trim().to_ascii_lowercase();
    let found = REGIONS.into_iter().find(|region| *region == wanted);
    found.ok_or(NoSuchRegion)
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

/// What counts where nothing is set in the app. It has to look the same as there.
pub fn given(env: &Env) -> Values {
    let read = |variable: Variable| {
        let value = variable.read(&said(env, variable.as_str())?);
        if value.is_none() {
            let name = variable.as_str();
            worker::console_error!("{name} at Cloudflare can't be right, so it does not count");
        }
        Some((variable, value?))
    };
    Variable::ALL.into_iter().filter_map(read).collect()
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
        let times = (WorkerClock.now(), report.took, report.tries);
        let fault = report.fault.map(FaultKind::as_str);
        note(|work| work.called(report.step.0, fault, times));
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
pub(crate) fn outside(env: &Env) -> Outside {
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
pub fn card_accounts(env: &Env, made_up: Option<Rc<NowOrLater>>) -> StripeAccounts {
    let outside = outside(env);
    let http = made_up.map_or(outside.http, |cards| cards);
    StripeAccounts::new(Outside { http, ..outside })
}

pub fn websites(env: &Env) -> CalledWebsites {
    CalledWebsites::new(outside(env))
}

pub fn old_systems(env: &Env) -> AllOldSystems {
    AllOldSystems::new(&outside(env))
}

pub fn apps(env: &Env) -> AllApps {
    AllApps::new(&outside(env))
}

pub fn text_accounts(env: &Env) -> TwilioAccounts {
    TwilioAccounts::new(outside(env))
}

pub fn videos(env: &Env) -> StreamHosts {
    StreamHosts::new(outside(env))
}

pub fn rooms(env: &Env) -> RealtimeHosts {
    RealtimeHosts::new(outside(env))
}

/// A try-out never asks the internet, so its check is made up too.
pub fn robots(env: &Env) -> Rc<dyn RobotChecks> {
    if is_try_out(env) {
        Rc::new(MadeUpRobots)
    } else {
        Rc::new(Turnstile::new(outside(env)))
    }
}

pub fn programs(env: &Env) -> DescribedPrograms {
    DescribedPrograms::new(outside(env))
}

pub fn move_side(env: &Env) -> MoveSide {
    MoveSide::new(outside(env))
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
    marketing: Option<Marketing>,
    /// In a try-out studio everything is kept here, and nothing is sent.
    kept: Option<KeptMail>,
}

#[derive(Debug)]
enum Marketing {
    Amazon(AmazonSes),
    Resend(Resend),
}

pub type KeptMail = Rc<Records>;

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

    fn knows_marketing_again(&self) -> bool {
        matches!(self.marketing, Some(Marketing::Resend(_)))
    }

    async fn send_marketing(&self, message: &MarketingMessage) -> Written<()> {
        match (&self.kept, &self.marketing) {
            (Some(store), _) => keep(store, &message.to, &message.subject, &message.text),
            (None, Some(Marketing::Amazon(amazon))) => amazon.send(message).await,
            (None, Some(Marketing::Resend(resend))) => resend.send(message).await,
            (None, None) => Written::Not(no_account()),
        }
    }
}

/// Lets a topic of Amazon tell us what became of emails.
pub async fn say_yes(env: &Env, topic: &Topic) -> Result<(), ServiceFault> {
    amazon::news::confirm(outside(env), topic).await
}

/// Whoever has set up both has gone to Amazon, because that takes more steps.
fn marketing(env: &Env, values: &Values) -> Option<Marketing> {
    let secret = |variable| values.get(variable).cloned();
    let text = |variable| secret(variable).map(|value| value.reveal().to_owned());
    let from = text(Variable::MarketingFrom)?;
    let keys = secret(Variable::SesKeyId).zip(secret(Variable::SesSecretKey));
    if let Some(((key_id, key), region)) = keys.zip(text(Variable::SesRegion)) {
        let account = AmazonAccount {
            key_id,
            key,
            region,
            from,
        };
        return Some(Marketing::Amazon(AmazonSes::new(outside(env), account)));
    }
    let key = secret(Variable::ResendKey)?;
    let account = ResendAccount { key, from };
    Some(Marketing::Resend(Resend::new(outside(env), account)))
}

pub fn messages(env: &Env, values: &Values, kept: Option<&KeptMail>) -> Mail {
    let from = values.get(Variable::EmailFrom);
    let from = from.map(|from| from.reveal().to_owned());
    Mail {
        kept: kept.map(Rc::clone),
        usual: CloudflareEmail {
            sender: env.send_email("EMAIL").ok().zip(from),
        },
        marketing: marketing(env, values),
    }
}

pub fn archive(env: &Env) -> BucketArchive {
    BucketArchive {
        bucket: env.bucket("FILES").ok(),
    }
}

/// Whether every change is copied to another company.
#[derive(Clone, Copy, Debug)]
pub enum LedgerSetting<L> {
    /// Nothing of it is set, or this is a try-out or a deployment for tests.
    Off,
    /// Something is missing or can't be right.
    Wrong,
    On(L),
}

/// What the settings of the ledger say, right or wrong.
pub fn ledger_to(env: &Env) -> Option<LedgerTo> {
    let to = LedgerTo {
        bucket: said(env, "LEDGER_BUCKET"),
        region: said(env, "LEDGER_REGION"),
        key_id: said(env, "LEDGER_KEY_ID"),
    };
    let is_set = to.bucket.is_some() || to.region.is_some() || to.key_id.is_some();
    is_set.then_some(to)
}

/// Only whoever can change the Worker sets this, and no role in the app: nobody who takes over an
/// owner's account can turn it off or send it elsewhere.
pub fn ledger(env: &Env) -> LedgerSetting<AmazonS3> {
    if is_try_out(env) || said(env, "TEST_OF").is_some() {
        return LedgerSetting::Off;
    }
    let names = [
        "LEDGER_BUCKET",
        "LEDGER_REGION",
        "LEDGER_KEY_ID",
        "LEDGER_KEY",
    ];
    let said_there = names.map(|name| said(env, name));
    if said_there.iter().all(Option::is_none) {
        return LedgerSetting::Off;
    }
    let account = match said_there {
        [Some(bucket), Some(region), Some(key_id), Some(key)] => {
            let keys = (Secret::new(key_id), Secret::new(key));
            let endpoint = said(env, "LEDGER_ENDPOINT");
            StorageAccount::read(keys, (&region, &bucket), endpoint.as_deref())
        }
        _ => None,
    };
    let Some(account) = account.filter(|_| root(env).is_some()) else {
        worker::console_error!(
            "the settings of the ledger are not whole, so nothing is sent there"
        );
        return LedgerSetting::Wrong;
    };
    LedgerSetting::On(AmazonS3::new(outside(env), account))
}
