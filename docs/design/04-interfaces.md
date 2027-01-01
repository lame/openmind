# 4. Interfaces

These are the seams of the system. The blocks marked `rust` on this page are compiled together as one file when this page is checked, with small stand-ins for the types from section 2.

Six habits come from an earlier project, where they held up across several outside services:

| Habit there | Here |
|---|---|
| One function makes every outside call | One `ServiceClient` makes every outside call |
| Reads are retried, a write is never sent twice | `Resend` must be named for each write; the compiler asks for it |
| An error names service, step and kind, never a value or address | `ServiceFault` has no field that could hold one |
| One connection class per provider knows its addresses and sign-in | One adapter module per provider |
| Narrow seams with only the allowed operations | Small ports, named for what we need, not for the provider |
| One place wires the real parts, tests pass fakes | One composition root in `api`, fakes in `testkit` |

## 4.1 Outside calls

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    // has a row in `connections`; the names match its CHECK list, by test
    Stripe, GoogleCalendar, GoogleBusiness, Meta, Threads, Tiktok, Youtube, Pinterest, Linkedin, Mailchimp,
    CloudflareEmail, Resend, Twilio, RealtimeKit, CloudflareStream, Mindbody, Arketa,
    // set up as variables, no row
    AmazonSes,
    // part of the platform, no row
    PushRelay, Broker, Webhook,
}

/// A closed list for each adapter: "stripe.create_payment", "mindbody.clients_page".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step(pub &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultKind {
    SignIn,        // credentials refused: a person must act
    RateLimited,   // try later
    Down,          // no answer, timeout or 5xx
    Refused,       // a clear no: our request is wrong or not allowed
    NotFound,
    ChangedFormat, // an answer we do not understand; never treated as empty
}

/// Safe to log and to show. It has no place for an address, a body or a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceFault {
    pub service: Service,
    pub step: Step,
    pub kind: FaultKind,
    pub status: Option<u16>,
    pub code: Option<SafeCode>,       // the provider's own short code: letters, digits, _ . : - and 64 at most
    pub retry_after: Option<SignedDuration>,
}

/// What we know after a write. "Maybe" is its own answer, and must be settled by reading back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written<T> { Done(T), Maybe(ServiceFault), Not(ServiceFault) }

/// Every write says what may happen if the answer is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resend {
    WithKey(IdempotencyKey), // the provider drops repeats of this key
    SameResult,              // a PUT or DELETE: twice is the same as once
    Never,                   // a lost answer becomes Written::Maybe
    OnlyIfBusy,              // the same, but again after a clear "too many requests"
}

/// An address is built from parts: `url.step(id).query("limit", "100")`. A part is encoded, so it
/// cannot change where the call goes. `Debug` prints no address, header value or body.
pub struct Request { pub method: Method, pub url: Url, pub headers: Vec<(&'static str, HeaderText)>, pub body: Option<Body> }
pub struct Limits { pub deadline: SignedDuration, pub max_bytes: usize }
pub struct Answer { pub status: u16, pub headers: Vec<(String, String)>, pub body: Vec<u8> }
pub enum NoAnswer { TimedOut, ConnectionLost, TooLarge }

#[async_trait(?Send)]
pub trait Http { async fn send(&self, request: &Request, limits: Limits) -> Result<Answer, NoAnswer>; }

pub trait Clock { fn now(&self) -> Timestamp; }
#[async_trait(?Send)]
pub trait Pause { async fn pause(&self, time: SignedDuration); }
pub trait Entropy { fn fill(&self, into: &mut [u8]); }

/// What an adapter tells the client about its provider, once.
pub struct Profile {
    pub service: Service,
    pub try_deadline: SignedDuration,   // one try: 10 s by default
    pub total_deadline: SignedDuration, // all tries: 25 s by default
    pub tries: u8,                      // 3 by default
    pub max_answer_bytes: usize,
    pub key_header: &'static str,       // the client adds the key, so an adapter cannot forget it
    pub read_kind: fn(&Answer) -> FaultKind,        // for a provider that uses a status its own way
    pub read_code: fn(&Answer) -> Option<SafeCode>, // finds the provider's error code, nothing else
}

/// The only code that calls `Http::send`. A lint rule bans it everywhere else.
impl ServiceClient {
    pub async fn read<T: DeserializeOwned>(&self, step: Step, request: Request) -> Result<T, ServiceFault>;
    pub async fn write<T: DeserializeOwned>(&self, step: Step, request: Request, resend: Resend) -> Written<T>;
}
```

There is no trait for the client itself: an adapter is tested with the real client over a fake `Http`, so its retries and faults are tested too. How many calls run at once for a provider is the effect runner's job.

How `ServiceClient` behaves:

- **Read:** up to `tries`, only after `Down` or `RateLimited`. The wait grows, with full jitter, and honours `Retry-After` up to 30 s. A longer wait is returned as a fault with `retry_after`, so the effect is planned for later instead of holding a request open.
- **Write:** `WithKey` and `SameResult` may be repeated within the total deadline. `Never` is sent once. A lost answer, a timeout or a 5xx gives `Maybe`, and so does a 2xx we cannot read. If any try was lost, a later refusal is still a `Maybe`, because the lost one may have worked.
- **Status to kind:** 401 and 403 are `SignIn`; 404 is `NotFound`; 408 and 5xx are `Down`; 429 is `RateLimited`; other 4xx are `Refused`; a redirect is `ChangedFormat`, and is never followed, because that could carry a secret elsewhere. An adapter can replace this for its provider (Meta answers 400 for an expired token).
- An answer is parsed into a struct for that call. A missing field, or a list with fewer rows than its own total, is `ChangedFormat`.
- Each call reports service, step, kind and time to `ServiceWatch`, which feeds the connection's health on the settings page.

## 4.2 Storage

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue { Null, Int(i64), Text(String) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbFault { Constraint(ConstraintName), Unavailable, Corrupt { column: &'static str }, TooLarge }

pub trait Row {
    fn int(&self, column: &'static str) -> Result<i64, DbFault>;
    fn text(&self, column: &'static str) -> Result<String, DbFault>;
    fn maybe_int(&self, column: &'static str) -> Result<Option<i64>, DbFault>;
    fn maybe_text(&self, column: &'static str) -> Result<Option<String>, DbFault>;
}

/// SQLite, in the same thread as the caller. Two versions: the Durable Object's, and rusqlite for tests.
pub trait Sql {
    fn run(&self, sql: &'static str, values: &[SqlValue]) -> Result<u64, DbFault>;
    fn rows<T>(&self, sql: &'static str, values: &[SqlValue],
               read: impl Fn(&dyn Row) -> Result<T, DbFault>) -> Result<Vec<T>, DbFault>;
    fn script(&self, sql: &'static str) -> Result<(), DbFault>; // the statements of a migration
    /// Undoes what `work` wrote, inside a transaction that goes on. For trying changes and keeping the outcome.
    fn aside<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self) -> Result<T, E>) -> Result<T, E>;
}

pub trait Database {
    type Tx: Sql;
    /// All or nothing. `work` is not async, so nothing can wait inside a transaction.
    fn transact<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self::Tx) -> Result<T, E>) -> Result<T, E>;
    /// Whatever `work` writes is undone. For questions, and for `app::preview`.
    fn look<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self::Tx) -> Result<T, E>) -> Result<T, E>;
}
```

The synchronous closure is the point: the compiler makes "no network call inside a transaction" true. A third version, for PostgreSQL elsewhere, is designed in [section 29](29-data-store.md). It keeps the closure, and may run it more than once.

Repositories are traits in `ports`, so `app` never sees SQL. One shows the pattern:

```rust
pub trait AppointmentRepo { // the main part
    fn options(&self) -> Result<Vec<OptionRow>, DbFault>;
    fn hours(&self, person: &Id<Person>, studio: &Id<Studio>) -> Result<OpenTimes, DbFault>;
    fn taken(&self, resource: Resource<'_>, within: Interval, own: Option<&Id<Session>>) -> Result<Vec<Interval>, DbFault>;
}
pub trait BookingRepo { // the main part
    fn live(&self, session: &Id<Session>, person: &Id<Person>) -> Result<Option<BookingRow>, DbFault>;
    fn filled(&self, session: &Id<Session>, but: &Id<Person>, now: Timestamp) -> Result<Filled, DbFault>;
    fn add(&self, booking: &BookingRow) -> Result<(), DbFault>;
    /// Writes only if the version is still the one that was read.
    fn change(&self, booking: &BookingRow) -> Result<Saved, DbFault>;
    fn first_in_line(&self, session: &Id<Session>, mode: Attendance) -> Result<Option<BookingRow>, DbFault>;
}
pub enum Saved { Yes, SomeoneElseChangedIt }

/// One company's data. `store` implements it over any `Database`, so `app` names neither.
pub type Work<'a, T> = &'a mut dyn FnMut(&dyn Repos) -> Result<T, DbFault>;
pub trait Store {
    fn change(&self, work: Work<'_, Ending>) -> Result<(), DbFault>; // Ending::Keep or Ending::Undo
    fn look(&self, work: Work<'_, ()>) -> Result<(), DbFault>;
}

/// Every repository, for one transaction. `store` implements it over any `Sql`.
pub trait Repos {
    fn appointments(&self) -> &dyn AppointmentRepo;
    fn bookings(&self) -> &dyn BookingRepo;
    fn ledger(&self) -> &dyn LedgerRepo;
    fn effects(&self) -> &dyn EffectRepo;
    fn events(&self) -> &dyn EventRepo;
    // people, schedule, products, orders, books, pay, messages, media, connections, imports, engine
}
pub trait LedgerRepo { fn post(&self, entry: &BalancedEntry) -> Result<(), DbFault>; }
pub trait EffectRepo {
    /// Adding the same once_key twice keeps the first.
    fn add(&self, effect: &NewEffect) -> Result<(), DbFault>;
    fn claim_due(&self, now: Timestamp, lease: SignedDuration, at_most: u8) -> Result<Vec<ClaimedEffect>, DbFault>;
    fn settle(&self, id: Id<EffectRow>, result: &EffectResult, now: Timestamp) -> Result<(), DbFault>;
}
pub trait EventRepo { fn add(&self, event: &DomainEvent, by: &Actor, at: Timestamp) -> Result<(), DbFault>; }
```

`BalancedEntry` can be made only by `BalancedEntry::new(lines) -> Result<_, NotBalanced>`, so an entry that does not sum to zero cannot reach the repository.

## 4.3 Commands and queries

Who may do what is a pure rule in `core::access`. Rules in `crates/policy` will take its place step by step ([section 27](27-access.md)):

```rust
pub enum Actor {
    Visitor,
    /// `held_back`: roles that wait for a second factor. Only `roles` count.
    Person { id: Id<Person>, roles: Vec<RoleAt>, held_back: Vec<RoleAt>, strength: Strength },
    /// Acts for a person, with less power than the person (section 15).
    Agent { person: Id<Person>, roles: Vec<RoleAt>, grant: Id<ApiGrant>, scopes: Vec<ApiScope> },
    // each with the first code that acts as one:
    // Job(JobName), Webhook(Service), Import(Id<ImportRun>), Operator { access: Id<SupportAccess>, may: OperatorMay },
}
pub enum Need {
    Public,
    SignedIn,                             // anyone, about themselves
    Own(Id<Person>),                      // that person; with the client screens, also a guardian who may act for them
    Can(Permission, Scope),               // a role that has the permission in the scope
    AnyOf(Vec<Need>),
    Fresh(Box<Need>),                     // and signed in within 10 minutes: to change how one signs in
    Strong(Box<Need>),                    // and, for staff, a recent second factor: refunds, payouts, roles, exports
}
pub enum Scope { Company, Studio(Id<Studio>) } // the studio of a booking or a class is looked up in the transaction
impl Actor { pub fn meets(&self, need: &Need) -> Result<(), Denied>; }
```

An action is one type, what the caller sends, with its facts:

```rust
pub struct Ask<'a> {
    pub actor: &'a Actor,
    pub session: Option<&'a Id<AuthSession>>, // the sign-in it came with
    pub now: Timestamp,
    pub ids: &'a dyn IdSource,
    pub entropy: &'a dyn Entropy,
    pub secrets: &'a Secrets,                 // the root key and the set-up code
}

pub struct Facts {
    pub name: &'static str,             // also the agent tool's name, so it never changes
    pub path: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub from: CalledFrom,               // OwnPages (the default choice in review) or StudioSites: also with a site session (section 16)
    pub scope: Option<ApiScope>,        // what an agent must have been granted. None: never by an agent
}
pub enum Risk {
    Draft,          // changes something only staff can see
    Change,         // changes the studio's day, and can be changed back
    ReachesPeople,  // sends, publishes or changes something a client counts on
    Money,          // charges, refunds, prices, pay
    Access,         // roles, connections, exports, deletion
}

pub trait Command: Serialize + DeserializeOwned {
    type Done: Serialize;
    const FACTS: Facts;
    const RISK: Risk;
    fn example() -> Self;               // shown in the API description, and run by a test
    /// Asked before `run`. There is no default, so a command without an answer does not compile.
    fn needs(&self) -> Need;
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Done, Stop>;
}
// Query is the same, without a risk. Its transaction is always undone.
pub enum Stop {
    Refused(Refusal),
    RefusedAndNoted(Refusal), // what was written before it stays: a wrong code must count
    Db(DbFault),
}
```

`app::actions::visit` names every action once. The routes, `generated/openapi.json`, `generated/mcp-tools.json`, `generated/permissions.md` and `web/src/api/generated.ts` all come from it. `npm run gen` writes them, and a hook refuses a commit in which one is out of date. What is generic over the action (`app::run`) is compiled again for each of them, so it only reads and writes JSON. The steps stand in functions without a type parameter.

`app::execute` is the one path for all commands: check the receipt, check `needs`, call `run`, save the receipt, commit. `app::preview` runs the same command and rolls the transaction back. In M1 it also describes the changes. So every command has a dry run without extra work. `risk` is the least it can be: the real risk is the higher of that and what the preview would send or charge. Moving an empty class is a `Change`; moving one with 12 bookings also messages 12 people, so it is `ReachesPeople`.

An answer type that holds something shown only once (an API key, a set-up code for an authenticator) belongs to a command with `SHOWN_ONCE`. The receipt then keeps no answer, and the request only as a keyed hash. Repeating the request says "made already, but shown only once", with a way to make a new one. Queries use the same `Need` and a read-only transaction. `generated/permissions.md` lists what each one needs, so a permission change shows up in review.

A visitor's request has no receipt, because strangers cannot be told apart and a guessed key would show another's answer. So a command open to visitors must itself be safe to repeat.

## 4.4 Effects

```rust
/// Everything Openmind asks the outside world to do. No other code may write to a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Effect {
    FollowPayment { payment: Id<Payment>, asked: Option<u32> }, // start, look, find or cancel: section 5
    FollowRefund { refund: Id<Refund>, asked: Option<u32> },
    ReadCards { person: Id<Person>, merchant: Id<Merchant> },
    RemoveCard(Id<PaymentMethod>),
    SetUpConnection(Id<Connection>), RenewConnection(Id<Connection>), // webhook addresses, our calendar, tokens
    SendMessage(Id<Message>), SyncAudience { connection: Id<Connection>, person: Id<Person> },
    PutCalendarEvent { connection: Id<Connection>, session: Id<Session> },
    RemoveCalendarEvent { connection: Id<Connection>, session: Id<Session> },
    FollowVideo { video: Id<Video>, asked: u32 }, RemoveVideo(Id<Video>),
    TendLiveRoom { event: Id<LiveEvent>, work: RoomWork }, // make, close, count, forget: section 26
    SendLive(LiveMail),                      // to a guest, to the host, to someone invited
    ForgetVisitors(Id<Experiment>),
    RemindToPost { post: Id<SocialPost>, at: Timestamp },
    TellOfTrouble { person: Id<Person>, at: Timestamp }, // to an owner: section 33
    TellOfFlag { test: Id<FlagTest>, person: Id<Person> }, // what a test did to a release by itself
    SendCampaign { campaign: Id<Campaign>, at: Timestamp, batch: u32 }, // the next ten people
    SendAutoEmail(Id<AutoEmail>),             // one of the emails that send themselves
    SendTestEmail { person: Id<Person>, email: TestedEmail, language: String, origin: String }, // to whoever asked for it
    SendReceipt { order: Id<Order>, refund: Option<Id<Refund>> },
    TellOfBill { order: Id<Order>, nth: u8 },      // with the bill, then 1 and 8 days after its last day
    TellOfBookings(Id<Person>), RemindOfVisit { booking: Id<Booking>, starts_at: Timestamp, at: Timestamp },
    TellOfRequest { person: Id<Person>, request: Id<AppointmentRequest>, version: Option<u32> },
    SendLastNotice { person: Id<Person>, address: Sealed, language: Option<Locale>, notice: Notice }, // to the address from before
    PublishPost(Id<SocialPost>), ReplyToComment(Id<SocialReply>), RefreshFeed(Id<SocialFeed>),
    TellServer(Id<WebhookTarget>), RebuildSite(Id<Site>),
    EraseOutside { person: Id<Person> }, // each thing other companies hold is a row in erasure_errands
}

pub struct NewEffect {
    pub effect: Effect,
    pub once_key: OnceKey,
    pub repeat: Repeat,         // Safe: may run again. Never: a crash midway means Uncertain
    pub class: EffectClass,
    pub merchant: Option<Id<Merchant>>, // held back while that merchant is not live
    pub lane: Lane,             // the one thing it changes: "order:ord_1", "event:con_1:ses_9"
    pub run_after: Timestamp,
    pub give_up_at: Timestamp,
}
pub enum EffectClass { Background, WaitedFor }
pub enum EffectResult {
    Done, TryAgain { at: Timestamp, fault: ServiceFault },
    Uncertain(ServiceFault), NeedsPerson(PersonReason), Failed(ServiceFault), Dropped(DropReason),
}

/// Handlers carry ids only and re-read the facts when they run, so they always act on today's truth.
#[async_trait(?Send)]
pub trait EffectHandler {
    async fn run(&self, effect: &ClaimedEffect) -> EffectResult;
    /// Finds out what really happened. It reads. A write made `WithKey` may instead be sent again
    /// with the same key while the provider still remembers it: that is the same question.
    async fn settle(&self, effect: &ClaimedEffect) -> EffectResult;
}
```

```
waiting ──claim──► running ──► done
   ▲                 │ ├─ TryAgain ──► waiting (later), until give_up_at ──► failed
   │                 │ ├─ Uncertain ─► uncertain ──settle──► done | waiting | needs_person
   │                 │ └─ Dropped (no longer true, no consent)
   └── lease ran out ┘   if repeat = safe; otherwise ► uncertain
```

**Lanes.** A lane names the one outside thing an effect changes, never a merchant or a mailbox, so one stuck refund cannot block other people. Within a lane, the oldest effect goes first. A lane is held by an effect that is `running`, `waiting` after a failed try, or `uncertain`. If several wait after a failed try, the oldest of them goes first, so two never wait for each other. One whose merchant is not live holds up nobody. `done`, `failed`, `dropped` and `needs_person` let it go. What goes to one kind of service (emails, marketing, texts, cards, connected apps, the rest) runs beside what goes to another, and how many calls run at once is limited for each kind, because the platform opens 6 connections at a time: [34](34-outages.md).

**Effects a person waits for** (`WaitedFor`): `FollowPayment`, `BeginSaveMethod`, `AdmitToRoom`, `SetUpConnection`, `RemovePaymentMethod`. They follow the same table, lanes and states. After the commit, the request itself claims the row with a 30 second lease and runs it.

**Their answers are not kept in receipts.** Checkout answers `{ order, payment }`, which is the same each time the key is repeated. The page then asks `GET /checkout/card-form`, which reads it from the provider. A form to save a card has its own row (`BeginSaveMethod` keeps the provider's id for it) and is read the same way. A room pass is issued again: for the same person that replaces the old one. So no secret is stored, and a repeated request gets a true answer.

**No other code may write to a provider.** The methods that return `Written` can be called only with an `EffectPermit`, which only the effect runner can make. It is left out of the traits below to keep them readable.

`failed`, `uncertain` for more than an hour, and `needs_person` each open a task for staff and show on the health page.

A connection's write is dropped with the reason "switched off" until its switch is on. This is a habit of the earlier project, moved from code to `connections.switches_json`: a new connection reads first, shows what it would do, and a person turns the writes on. Pressing "Connect" on the page of [section 23](23-connections.md) is that yes: the page says before what the app will do.

## 4.5 Jobs

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobName { MakeSessions, FinishSessions, MoveWaitlists, SettleVisits, BillMemberships, EarnRevenue, ExpirePasses, ForgetArrivals, RewardFriends, WriteToClients,
                   DueMessages, RuleTags, Measures, CheckBooks, SettlePayments, CloseLiveRooms,
                   CheckConnections, CompareApps, FillQueues, SocialMeasures, SocialInbox, Feeds, MoveShares, ChangeFlags, WebhookFanOut,
                   Playbooks, Recipes, BackUp, TryBackup, NoteErased, WatchHealth, Retention, ImportStep }

pub enum Next { At(Timestamp), Again }          // Again: more to do, continue with the saved cursor
pub struct JobStep { pub next: Next, pub did: Counts }
pub enum JobMode { Preview, Apply }
/// `LiveOnly` jobs are given `LiveMerchant` proofs and skip every other merchant.
pub enum Reach { Inside, LiveOnly }

pub trait Job {
    const NAME: JobName;
    const REACH: Reach;
    type Cursor: Serialize + DeserializeOwned + Default;
    /// One short step, at most 200 rows. The cursor is saved in the same transaction.
    fn step(&self, repos: &dyn Repos, ask: &Ask<'_>, cursor: &mut Self::Cursor, mode: JobMode) -> Result<JobStep, DbFault>;
}
```

`LiveOnly`: MoveWaitlists, MarkNoShows, BillMemberships, EarnRevenue, ExpirePasses, DueMessages, CheckBooks, FillQueues, WebhookFanOut. For each of them a named test runs a week over a `shadow` merchant and expects no change, no effect and no journal entry.

A job only changes our own tables and adds effects, so it needs no network. `Preview` runs the same step and rolls it back, which gives every job a dry run. After every step the alarm is set to the earliest `jobs.next_at` or due effect. A job that fails five times in a row is paused and opens a task; the other jobs go on.

## 4.6 Ports to the outside

Named for the need. Each has a fake in `testkit` that can also fail in every way the port allows, and one contract test suite that the fake and each adapter must pass.

```rust
#[async_trait(?Send)]
pub trait Payments {
    async fn start(&self, ask: &PaymentAsk) -> Written<PaymentSeen>;
    /// Also gives the client secret while the payment still needs the client.
    async fn look(&self, payment: &ProviderPayment) -> Result<PaymentSeen, ServiceFault>;
    /// For a payment whose number at the provider we never got.
    async fn find(&self, payment: &Id<Payment>, first_sent: Timestamp) -> Result<Option<PaymentSeen>, ServiceFault>;
    /// Twice is the same as once. The answer says what is true now: cancelled, or paid just before.
    async fn cancel(&self, payment: &ProviderPayment) -> Written<PaymentSeen>;
    async fn refund(&self, ask: &RefundAsk) -> Written<RefundSeen>;
    async fn refunds_of(&self, payment: &ProviderPayment) -> Result<Vec<RefundSeen>, ServiceFault>;
    async fn look_refund(&self, refund: &ProviderRefund) -> Result<RefundSeen, ServiceFault>;
    async fn customer(&self, person: &Id<Person>) -> Written<ProviderCustomer>;
    async fn save_method(&self, customer: &ProviderCustomer) -> Written<ClientSecret>;
    async fn methods(&self, customer: &ProviderCustomer) -> Result<Vec<MethodSeen>, ServiceFault>;
    async fn remove_method(&self, method: &ProviderMethod) -> Written<()>;
    async fn moves(&self, ask: &MovesAsk) -> Result<MovesPage, ServiceFault>; // fees, refunds, disputes, payouts
    fn read_notice(&self, signature: &str, body: &[u8], now: Timestamp) -> Result<PaymentNotice, NotGenuine>;
}

/// `SendAccepted` is not "delivered". Delivery arrives later through `read_receipt`.
#[async_trait(?Send)]
pub trait MessageSender {
    fn channel(&self) -> Channel;
    async fn send(&self, message: &OutgoingMessage) -> Written<SendAccepted>;
    fn takes_marketing(&self) -> bool;     // Cloudflare Email answers false
    async fn send_marketing(&self, message: &MarketingMessage) -> Written<SendAccepted>; // built only from `Agreed`
    fn read_receipt(&self, headers: &WebhookHeaders, body: &[u8], now: Timestamp) -> Result<Vec<DeliveryReceipt>, NotGenuine>;
}

#[async_trait(?Send)]
pub trait Audience { // a newsletter tool the company already uses
    async fn put(&self, member: &AudienceMember) -> Written<()>; // consent must be in hand to build the type
    async fn forget(&self, email: &Email) -> Written<()>;
}

/// The one way to all connected apps; section 23.
pub trait OutsideApps {
    fn sign_in(&self, provider: AppProvider) -> &dyn AppSignIn;
    fn google_calendar(&self) -> &dyn Calendar;
}

#[async_trait(?Send)]
pub trait AppSignIn { // one for each provider
    async fn exchange(&self, code: &AppCode) -> Result<Granted, ServiceFault>;
    async fn renew(&self, registration: &Registration, lasting: &Secret) -> Result<Renewed, ServiceFault>;
    async fn give_back(&self, lasting: &Secret) -> Written<()>;
}

#[async_trait(?Send)]
pub trait Calendar { // writes only in a calendar this app created
    async fn make(&self, access: &Secret, name: &str, time_zone: &str) -> Written<String>;
    async fn put(&self, calendar: OurCalendar<'_>, event: &CalendarEvent) -> Written<Put>; // Put: Done, CalendarGone
    async fn remove(&self, calendar: OurCalendar<'_>, event: &str) -> Written<()>;
}

#[async_trait(?Send)]
pub trait VideoHost { // section 26. The browser sends the file to the place itself
    async fn minutes_left(&self) -> Result<Option<u64>, ServiceFault>;
    async fn make_place(&self, upload: &NewUpload) -> Written<UploadPlace>;
    async fn all(&self) -> Result<Vec<HostedVideo>, ServiceFault>;
    async fn look(&self, host_ref: &str) -> Result<HostedVideo, ServiceFault>;
    async fn lock(&self, host_ref: &str) -> Written<()>; // plays only with a pass from now on
    async fn remove(&self, host_ref: &str) -> Written<()>;
    async fn pass(&self, host_ref: &str, until: Timestamp) -> Result<Secret, ServiceFault>;
}

#[async_trait(?Send)]
pub trait RoomHost { // a shape proven in live workshops
    async fn prepare(&self, company: &str) -> Written<String>; // the place for its rooms, with the roles
    async fn make_room(&self, place: &str, room: &NewRoom) -> Written<String>;
    async fn admit(&self, room: RoomAt<'_>, who: &Entrant) -> Written<Secret>;
    async fn close(&self, room: RoomAt<'_>) -> Written<()>;
    async fn stays(&self, room: RoomAt<'_>) -> Result<Stays, ServiceFault>;
    async fn forget(&self, room: RoomAt<'_>) -> Written<bool>; // false: there are more
}

#[async_trait(?Send)]
pub trait SocialChannel { // one for each network; section 14
    fn rules(&self) -> &'static ChannelRules;       // kinds, text length, media sizes, posts in a day
    async fn publish(&self, post: &PostAsk) -> Written<PublishedPost>;
    async fn find(&self, post: &PostAsk) -> Result<Option<PublishedPost>, ServiceFault>; // settles a Maybe
    async fn measures(&self, post: &PublishedPost) -> Result<SocialCounts, ServiceFault>;
    async fn recent(&self, after: ReadCursor) -> Result<Page<ChannelPost, ReadCursor>, ServiceFault>; // for the feed
    async fn comments(&self, after: ReadCursor) -> Result<Page<ChannelComment, ReadCursor>, ServiceFault>;
    async fn reply(&self, to: &ChannelComment, text: &str) -> Written<PublishedPost>;
    async fn renew(&self) -> Written<SealedCredentials>;
}

#[async_trait(?Send)]
pub trait Files { // the database knows what a file is; only its bytes are here
    async fn put(&self, part: &FilePart, bytes: Vec<u8>) -> Written<()>; // a file and a number; a picture has one part
    async fn get(&self, part: &FilePart) -> Result<Option<Vec<u8>>, ServiceFault>;
    async fn delete(&self, part: &FilePart) -> Written<()>;
}

pub trait Sealer { // encrypts credentials and push tokens before they are stored
    fn seal(&self, purpose: SealPurpose, plain: &Secret) -> Sealed;
    fn open(&self, purpose: SealPurpose, sealed: &Sealed) -> Result<Secret, CannotOpen>;
}
pub trait IdSource { fn next(&self, prefix: &'static str) -> String; }
```

`AudienceMember::new` needs a `MarketingConsent`, which is made only from a `granted` consent row. The seam cannot add someone who did not agree.

## 4.7 Import readers

```rust
#[async_trait(?Send)]
pub trait SourceReader {
    fn source(&self) -> Source;
    /// What this source can give, and what it cannot. Shown to the person before anything is read.
    fn offers(&self) -> &'static [PartOffer];
    async fn estimate(&self, part: ImportPart) -> Result<Estimate, ServiceFault>; // rows, calls and cost
    async fn read(&self, part: ImportPart, after: ReadCursor) -> Result<Page<OutsideRecord, ReadCursor>, ServiceFault>;
}
```

Section 8 has the record types and the engine.

## 4.8 The composition root

`crates/api/src/wiring.rs` is the only file that builds adapters.

```rust
pub struct Outside {
    pub payments: BTreeMap<Id<Merchant>, Rc<dyn Payments>>,
    pub senders: BTreeMap<(Channel, Purpose), Rc<dyn MessageSender>>,
    pub calendar: Rc<dyn CalendarFor>, pub videos: Rc<dyn VideoHosts>, pub rooms: Rc<dyn RoomHosts>,
    pub social: Rc<dyn SocialFor>, pub files: Rc<dyn Files>, pub sealer: Rc<dyn Sealer>,
    pub clock: Rc<dyn Clock>, pub entropy: Rc<dyn Entropy>,
}
```

Missing settings give a `NotSetUp` adapter that answers `SignIn`, so an instance without video works, and the settings page says what is missing. `DbFault` and `NoAnswer` never reach a client: they become a `Problem` with a reference number.
