//! What an action is.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use openmind_contract::card_readers::NoReaders;
use openmind_contract::problem::{FieldCode, FieldProblem, Param, ProblemCode};
use openmind_contract::site_sessions::SiteCookie;
use openmind_core::access::{Actor, ApiScope, Need};
use openmind_core::agent::Program;
use openmind_core::card_account::AccountKeys;
use openmind_core::connection::Connection;
use openmind_core::id::{AuthSession, Id, Kind, Person, Site};
use openmind_core::keys::RootKey;
use openmind_core::outside::Identity;
use openmind_core::secret::Secret;
use openmind_core::texting::TextKeys;
use openmind_core::variable::Values;
use openmind_ports::ambient::{Entropy, IdSource};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::linked::Granted;
use openmind_ports::payments::{MethodSeen, PaymentSeen, ReaderSeen};
use openmind_ports::repos::Repos;
use openmind_ports::repos::sites::SiteRow;
use openmind_ports::texts::AccountSeen;
use openmind_ports::videos::{HostedVideo, UploadPlace};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::checkout::robots::Seen;
use crate::pieces::Pieces;

/// What the installer gave this instance.
#[derive(Clone, Debug)]
pub struct Secrets {
    pub root: RootKey,
    /// Opens the first set-up. Never used again afterwards.
    pub set_up_code: Option<Secret>,
    /// What counts in this deployment now: what was set in the app, or else what was given.
    pub variables: Values,
    /// What the installer gave.
    pub given: Values,
    /// It gets its variables from the live deployment, and changes none.
    pub is_test: bool,
    /// Its numbers go to a monitoring, which tells someone when it needs a person.
    pub is_monitored: bool,
}

/// What another service said, asked before the change began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// Who signs in.
    Identity(Identity),
    /// What a program is.
    Program(Program),
    /// These keys open an account that takes cards.
    CardAccount(AccountKeys),
    /// The old system of a studio let us in, and this opens it for now.
    OldSystem(Secret),
    /// How a payment stands.
    Payment(Box<PaymentSeen>),
    /// Whether a person is at the payment box.
    Robot(Seen),
    /// Opens a form to save a card in.
    SaveForm(Secret),
    /// The cards that Stripe keeps of the caller.
    Cards(Vec<MethodSeen>),
    /// The card readers of a merchant, or why we do not know them.
    Readers(Result<Vec<ReaderSeen>, NoReaders>),
    /// The account that apps are connected to, and its keys.
    Granted(Granted),
    /// These keys open an account that sends texts, and how it stands.
    TextKeys(TextKeys, AccountSeen),
    /// How such an account stands. `None` if it no longer takes our keys.
    TextAccount {
        /// The keys that were tried, as they are kept. There may be others by now.
        sealed: Option<String>,
        seen: Option<AccountSeen>,
    },
    /// Where the file of a new video goes.
    VideoPlace(UploadPlace),
    /// All videos in the account.
    HostedVideos(Vec<HostedVideo>),
    /// Where a video plays for whoever asked, and until when.
    VideoAddress { url: Secret, until: Timestamp },
    /// Lets whoever asked into a live room. `None` when the service gave nothing.
    LivePass(Option<Secret>),
}

/// A web page with another address than ours, from which something was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// As the browser says it, and only a browser says it truly.
    pub origin: String,
    /// The website, if the studio wrote this address down.
    pub site: Option<SiteRow>,
    /// Its own server asks, and showed the key it has for that.
    pub is_server: bool,
    /// What the browser keeps for us there. It helps only to renew a sign-in and to end it.
    pub cookie: Option<Secret>,
}

/// The ticket of the payment box, and the network that it is asked from.
#[derive(Clone, PartialEq, Eq)]
pub struct AtBox {
    pub ticket: Secret,
    /// What the box got for the code of a saved card.
    pub opened: Option<Secret>,
    pub network: String,
}

impl std::fmt::Debug for AtBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AtBox")
    }
}

/// Who asks, and when.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub actor: &'a Actor,
    /// `None` for our own pages, and for whoever is no page.
    pub page: Option<&'a Page>,
    /// How the browser of whoever asks reached us.
    pub connection: Connection,
    /// The network address of whoever asks, to count tries by. Empty where nobody knows it.
    pub network: &'a str,
    /// What our payment box brings. It is on our own page, in a frame of a website.
    pub at_box: Option<&'a AtBox>,
    /// The sign-in the request came with. An agent has none.
    pub session: Option<&'a Id<AuthSession>>,
    /// The secret of a computer that a studio trusts at its desk, as the browser sent it.
    pub desk: Option<&'a Secret>,
    pub now: Timestamp,
    /// The address the request came to, such as `https://studio.example`.
    pub origin: &'a str,
    pub ids: &'a dyn IdSource,
    pub entropy: &'a dyn Entropy,
    pub secrets: &'a Secrets,
    /// Whether an email service that takes marketing is connected.
    pub sends_marketing: bool,
    /// What another service said, asked before the change began.
    pub outside: Option<&'a Said>,
    /// Where a question keeps what it read, when it may be asked again. A change is made in one go.
    pub pieces: Option<&'a Pieces>,
}

impl Ask<'_> {
    pub fn new_id<K: Kind>(&self) -> Result<Id<K>, DbFault> {
        let id = self.ids.next(K::PREFIX);
        id.parse().map_err(|_| DbFault::Corrupt { column: "id" })
    }

    pub fn random<const N: usize>(&self) -> [u8; N] {
        let mut bytes = [0; N];
        self.entropy.fill(&mut bytes);
        bytes
    }

    /// The person who asks, or for whom an agent asks.
    pub fn person(&self) -> Result<&Id<Person>, Stop> {
        match self.actor {
            Actor::Visitor | Actor::Job(_) => Err(ProblemCode::NeedsSignIn.into()),
            Actor::Person { id, .. }
            | Actor::Agent { person: id, .. }
            | Actor::OnSite { person: id, .. } => Ok(id),
        }
    }

    /// Whether the server of a website asks. What it gets stays there.
    pub fn is_from_server(&self) -> bool {
        self.page.is_some_and(|page| page.is_server)
    }

    /// Whether a website of the studio asks, or any other page.
    pub fn is_from_elsewhere(&self) -> bool {
        self.page.is_some() || matches!(self.actor, Actor::OnSite { .. })
    }

    /// A website asks for what is done on this page of ours.
    pub fn on_our_pages(&self, path: &str) -> Stop {
        let url = Param::Text(format!("{}{path}", self.origin));
        Refusal {
            params: BTreeMap::from([("url".to_owned(), url)]),
            ..ProblemCode::OnOurPagesOnly.into()
        }
        .into()
    }

    /// For what someone who works here sees or does about their work without a permission of its
    /// own.
    pub fn check_not_held_back(&self) -> Result<(), Stop> {
        self.check_not_at_desk()?;
        if self.actor.is_held_back() {
            return Err(ProblemCode::NeedsSecondFactor.into());
        }
        Ok(())
    }

    /// For what is more than the work at the desk, though the role there allows it elsewhere. With a
    /// second factor it goes on.
    pub fn check_not_at_desk(&self) -> Result<(), Stop> {
        if self.actor.is_at_desk() {
            return Err(ProblemCode::NeedsStrongSignIn.into());
        }
        Ok(())
    }

    /// Refuses a website where the studio lets nobody pay.
    pub fn check_may_pay_here(&self) -> Result<(), Stop> {
        let Some(page) = self.page else {
            return Ok(());
        };
        let may = page.site.as_ref().is_some_and(|site| site.allows.payment);
        may.then_some(())
            .ok_or_else(|| ProblemCode::TurnedOffHere.into())
    }
}

impl fmt::Debug for Ask<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ask")
            .field("actor", self.actor)
            .field("now", &self.now)
            .finish_non_exhaustive()
    }
}

/// The least a command can do to the studio. The real risk may turn out higher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Changes something only staff can see.
    Draft,
    /// Changes the studio's day, and can be changed back.
    Change,
    /// Sends, publishes or changes something a client counts on.
    ReachesPeople,
    /// Charges, refunds, prices, pay.
    Money,
    /// Roles, connections, exports, deletion.
    Access,
}

/// Which web pages may call it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalledFrom {
    OwnPages,
    /// Also the studio's own website.
    StudioSites,
}

/// What the API description and the agent tools say about an action.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    /// In snake case, and never changed: it is the tool's name.
    pub name: &'static str,
    pub path: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub from: CalledFrom,
    /// What a person must have granted to an agent. `None`: an agent can never do it.
    pub scope: Option<ApiScope>,
}

/// A request that cannot be met, in facts the app can turn into a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: ProblemCode,
    pub params: BTreeMap<String, Param>,
    pub fields: Vec<FieldProblem>,
}

impl From<ProblemCode> for Refusal {
    fn from(code: ProblemCode) -> Self {
        Self {
            code,
            params: BTreeMap::new(),
            fields: Vec::new(),
        }
    }
}

impl Refusal {
    /// One field that cannot be read.
    pub fn wrong(field: &str) -> Self {
        Self::fields(&[(field, FieldCode::WrongForm)])
    }

    pub fn fields(wrong: &[(&str, FieldCode)]) -> Self {
        let fields = wrong.iter().map(|(field, code)| FieldProblem {
            field: (*field).to_owned(),
            code: *code,
        });
        Self {
            fields: fields.collect(),
            ..ProblemCode::WrongFields.into()
        }
    }
}

/// Why an action ended without an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Refused(Refusal),
    /// The same, but what was written before it stays, such as a wrong try that must count.
    RefusedAndNoted(Refusal),
    Db(DbFault),
}

impl From<DbFault> for Stop {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<ProblemCode> for Stop {
    fn from(code: ProblemCode) -> Self {
        Self::Refused(code.into())
    }
}

/// What a command does to the sign-in of the browser or phone that sent it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionChange {
    None,
    /// The browser gets it as a cookie that scripts cannot read.
    Start(Secret),
    /// The same, and the browser is a computer of the desk from now on.
    StartDesk {
        turn: Secret,
        computer: Secret,
    },
    End,
    /// The same for a website of the studio, beside that of our own pages.
    StartOnSite(SiteCookie),
    EndOnSite(Id<Site>),
}

/// How the rules in `policy` learn who may do an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuledBy {
    /// From what it needs. Nothing more shows once it reads.
    Needs,
    /// From what it needs, asked at the place where the thing is.
    There,
    /// From what it says that it takes, at the place where the thing is. For an action that takes more
    /// for one thing, or one input, than for another.
    TakesThere,
    /// The same, for what belongs to no studio.
    TakesAnywhere,
    /// From what it is about, by rules that name it.
    About,
    /// The same. Whoever has nothing to do with it hears that it is not there.
    Hidden,
    /// It is for the owner alone. Anyone else hears that it is not there.
    Own,
    /// The same, and for whoever may book for the owner or pays for it.
    Family,
}

/// Changes something. The type is what the caller sends.
pub trait Command: Serialize + DeserializeOwned {
    type Done: Serialize;
    const FACTS: Facts;
    const RISK: Risk;
    /// The answer holds a secret, so no copy is kept to answer the same request a second time.
    const SHOWN_ONCE: bool = false;
    /// Whether it is kept that this person sent it, so that the same request does nothing twice. Only
    /// for what may be done twice without harm, and where nothing about anyone is to be kept.
    const IS_REMEMBERED: bool = true;
    const RULED_BY: RuledBy = RuledBy::Needs;

    /// Whether `run` reads in pieces before it changes anything. Then it is asked again until it has
    /// read everything, and what it does before that is undone.
    const SEARCHES_FIRST: bool = false;

    /// Shown in the API description, and run by a test.
    fn example() -> Self;
    /// Asked before `run`. There is no default, so a command that forgets it does not compile.
    fn needs(&self) -> Need;
    /// For a command whose risk depends on what it is given. `RISK` is then the highest.
    fn risk(&self) -> Risk {
        Self::RISK
    }
    /// For an action whose rules ask what it is about. Read in the same transaction, before anything
    /// is changed. What is not there belongs to nobody. Only tests ask it so far.
    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(About::default())
    }
    /// For one that is about several things. Each is a question of its own, and one no is a no.
    fn about_each(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        Ok(vec![self.about(repos, ask)?])
    }
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Done, Stop>;
    fn session(_done: &Self::Done) -> SessionChange {
        SessionChange::None
    }
}

/// Answers a question, and changes nothing. The type is what the caller sends.
pub trait Query: Serialize + DeserializeOwned {
    type Answer: Serialize;
    const FACTS: Facts;
    const RULED_BY: RuledBy = RuledBy::Needs;

    fn example() -> Self;
    fn needs(&self) -> Need;
    /// For an action whose rules ask what it is about. Read in the same transaction, before anything
    /// is changed. What is not there belongs to nobody. Only tests ask it so far.
    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(About::default())
    }
    /// For one that is about several things. Each is a question of its own, and one no is a no.
    fn about_each(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        Ok(vec![self.about(repos, ask)?])
    }
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Answer, Stop>;
}
