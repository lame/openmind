# 4. Interfaces

These are the seams of the system. The blocks marked `rust` on this page are compiled together as one file when this page is checked, with small stand-ins for the types from section 2.

Six habits come from Mat & Maternity, where they held up across Mindbody, Google, Mailchimp, Behold and Cloudflare:

| Habit there | Here |
|---|---|
| One function makes every outside call (`service_request.mjs`) | One `ServiceClient` makes every outside call |
| Reads are retried, a write is never sent twice | `Resend` must be named for each write; the compiler asks for it |
| An error names service, step and kind, never a value or address | `ServiceFault` has no field that could hold one |
| One connection class per provider knows its addresses and sign-in | One adapter module per provider |
| Narrow seams with only the allowed operations (`clients/seams/mailchimp.mjs`) | Small ports, named for what we need, not for the provider |
| One place wires the real parts (`deps.js`), tests pass fakes | One composition root in `api`, fakes in `testkit` |

## 4.1 Outside calls

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service { Stripe, CloudflareStream, CloudflareEmail, RealtimeKit, Resend, Twilio, Mailchimp,
                   GoogleCalendar, Meta, PushRelay, Mindbody, Arketa, Broker }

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
}

pub struct HttpRequest {
    pub method: Method,
    pub url: Url,
    pub headers: Vec<(&'static str, HeaderText)>, // HeaderText hides secrets in Debug
    pub body: Body,
    pub deadline: SignedDuration,
    pub max_answer_bytes: usize,
}
pub struct HttpAnswer { pub status: u16, pub headers: Vec<(String, String)>, pub body: Vec<u8> }
pub enum NoAnswer { TimedOut, ConnectionLost, TooLarge }

#[async_trait(?Send)]
pub trait Http { async fn send(&self, request: HttpRequest) -> Result<HttpAnswer, NoAnswer>; }

pub trait Clock { fn now(&self) -> Timestamp; }
#[async_trait(?Send)]
pub trait Pause { async fn pause(&self, time: SignedDuration); }
pub trait Entropy { fn bytes(&self, into: &mut [u8]); }

/// What an adapter tells the client about its provider, once.
pub struct Profile {
    pub service: Service,
    pub try_deadline: SignedDuration,   // one try: 10 s by default
    pub total_deadline: SignedDuration, // all tries: 25 s by default
    pub read_tries: u8,                 // 3 by default
    pub calls_at_once: u8,              // at most 4 of the platform's 6
    pub read_code: fn(&[u8]) -> Option<SafeCode>, // finds the provider's error code, nothing else
}

pub struct Read { pub step: Step, pub request: HttpRequest }
pub struct Write { pub step: Step, pub request: HttpRequest, pub resend: Resend }

/// The only code that calls `Http::send`. A lint rule bans it everywhere else.
#[async_trait(?Send)]
pub trait Caller {
    async fn read<T: DeserializeOwned>(&self, call: Read) -> Result<T, ServiceFault> where Self: Sized;
    async fn write<T: DeserializeOwned>(&self, call: Write) -> Written<T> where Self: Sized;
}
```

How `ServiceClient` (the one `Caller`) behaves:

- **Read:** up to `read_tries`, only after `Down` or `RateLimited`. The wait grows, with full jitter, and honours `Retry-After` up to 30 s. A longer wait is returned as a fault with `retry_after`, so the effect is planned for later instead of holding a request open.
- **Write:** `WithKey` and `SameResult` may be repeated within the total deadline. `Never` is sent once. A lost answer, a timeout or a 5xx on it gives `Maybe`.
- **Status to kind:** 401 and 403 are `SignIn`; 404 is `NotFound`; 408 and 5xx are `Down`; 429 is `RateLimited`; other 4xx are `Refused`. An adapter can replace this for its provider (Meta answers 400 for an expired token).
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
}

pub trait Database {
    type Tx: Sql;
    /// All or nothing. `work` is not async, so nothing can wait inside a transaction.
    fn transact<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self::Tx) -> Result<T, E>) -> Result<T, E>;
    fn look<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self::Tx) -> Result<T, E>) -> Result<T, E>;
}
```

The synchronous closure is the point: the compiler makes "no network call inside a transaction" true.

Repositories are traits in `ports`, so `app` never sees SQL. One shows the pattern:

```rust
pub trait BookingRepo {
    fn facts(&self, session: Id<Session>, person: Id<Person>, now: Timestamp) -> Result<Option<BookingFacts>, DbFault>;
    fn insert(&self, booking: &NewBooking) -> Result<(), DbFault>;
    /// Writes only if the version is still the one that was read.
    fn set_state(&self, id: Id<Booking>, seen: Version, to: BookingState, now: Timestamp) -> Result<Saved, DbFault>;
    fn next_in_line(&self, session: Id<Session>) -> Result<Option<Id<Booking>>, DbFault>;
}
pub enum Saved { Yes, SomeoneElseChangedIt }

/// Every repository, for one transaction. `store` implements it over any `Sql`.
pub trait Repos {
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

```rust
pub struct Ask<'a> { pub actor: &'a Actor, pub now: Timestamp, pub ids: &'a dyn IdSource, pub company: &'a CompanyFacts }

pub enum Actor {
    Person { id: Id<Person>, roles: Roles, strength: Strength, on: ClientApp },
    Job(JobName), Webhook(Service), Import(Id<ImportRun>),
    Operator { grant: Id<SupportGrant> },
}

pub trait Command {
    type Done: Serialize;
    type Refusal: Into<Problem>;
    const NAME: &'static str;
    /// Asked before `run`. There is no default, so a command without an answer does not compile.
    fn needs(&self) -> Need;
    fn run(self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Done, Stop<Self::Refusal>>;
}
pub enum Stop<R> { Refused(R), Db(DbFault) }

pub enum Need {
    Public,
    Self_(Id<Person>),                    // that person or a guardian who may act for them
    Can(Permission, Scope),               // a role that has the permission in the scope
    AnyOf(Vec<Need>),
    Strong(Box<Need>),                    // and a recent passkey or code: refunds, payouts, roles, exports
}
pub enum Scope { Company, Studio(Id<Studio>), StudioOf(Subject) } // StudioOf is looked up in the transaction
```

`app::execute` is the one path for all commands: check the receipt, check `needs`, call `run`, save the receipt, commit. Queries use the same `Need` and a read-only transaction. A test lists all commands and queries, and compares each one's `Need` with a checked-in table, so a permission change shows up in review.

## 4.4 Effects

```rust
/// Everything Openmind asks the outside world to do. No other code may write to a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Effect {
    StartPayment(Id<Payment>), RefundPayment(Id<Refund>), CheckPayment(Id<Payment>),
    RemovePaymentMethod(Id<PaymentMethod>),
    SendMessage(Id<Message>), SyncAudience { connection: Id<Connection>, person: Id<Person> },
    PutCalendarEvent { connection: Id<Connection>, session: Id<Session> },
    RemoveCalendarEvent { connection: Id<Connection>, session: Id<Session> },
    IngestVideo(Id<Video>), RemoveVideo(Id<Video>),
    OpenLiveRoom(Id<LiveRoom>), CloseLiveRoom(Id<LiveRoom>), ForgetLiveRoom(Id<LiveRoom>),
    PublishPost(Id<SocialPost>),
    ForgetOutside { connection: Id<Connection>, person: Id<Person> },
}

pub struct NewEffect {
    pub effect: Effect,
    pub once_key: OnceKey,
    pub repeat: Repeat,         // Safe: may run again. Never: a crash midway means Uncertain
    pub lane: Lane,             // effects in one lane run one at a time, in order
    pub run_after: Timestamp,
    pub give_up_at: Timestamp,
}
pub enum EffectResult {
    Done, TryAgain { at: Timestamp, fault: ServiceFault },
    Uncertain(ServiceFault), NeedsPerson(PersonReason), Failed(ServiceFault), Dropped(DropReason),
}

/// Handlers carry ids only and re-read the facts when they run, so they always act on today's truth.
#[async_trait(?Send)]
pub trait EffectHandler {
    async fn run(&self, effect: &ClaimedEffect) -> EffectResult;
    /// Finds out what really happened. Reads only.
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

`failed`, `uncertain` for more than an hour, and `needs_person` each open a task for staff and show on the health page.

A connection's write is dropped with the reason "switched off" until its switch is on. This is Mat & Maternity's `..._PROVEN` habit, moved from code to `connections.switches_json`: a new connection reads first, shows what it would do, and a person turns the writes on.

## 4.5 Jobs

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobName { ReleaseHolds, MakeSessions, FinishSessions, BillMemberships, EarnRevenue, ExpirePasses,
                   DueMessages, RuleTags, Measures, CheckBooks, SettlePayments, CloseLiveRooms,
                   CheckConnections, Backup, Retention, Erase, ImportStep }

pub enum Next { At(Timestamp), Again }          // Again: more to do, continue with the saved cursor
pub struct JobStep { pub next: Next, pub did: Counts }
pub enum JobMode { Preview, Apply }

pub trait Job {
    const NAME: JobName;
    type Cursor: Serialize + DeserializeOwned + Default;
    /// One short step, at most 200 rows. The cursor is saved in the same transaction.
    fn step(&self, repos: &dyn Repos, ask: &Ask<'_>, cursor: &mut Self::Cursor, mode: JobMode) -> Result<JobStep, DbFault>;
}
```

A job only changes our own tables and adds effects, so it needs no network. `Preview` runs the same step and rolls it back, which gives every job the dry run that Mat & Maternity's have. After every step the alarm is set to the earliest `jobs.next_at` or due effect. A job that fails five times in a row is paused and opens a task; the other jobs go on.

## 4.6 Ports to the outside

Named for the need. Each has a fake in `testkit` that can also fail in every way the port allows, and one contract test suite that the fake and each adapter must pass.

```rust
#[async_trait(?Send)]
pub trait Payments {
    async fn start(&self, ask: &PaymentAsk) -> Written<PaymentStart>;
    async fn look(&self, payment: &PaymentLookup) -> Result<Option<PaymentSeen>, ServiceFault>;
    async fn refund(&self, ask: &RefundAsk) -> Written<RefundSeen>;
    async fn save_method_session(&self, ask: &SaveMethodAsk) -> Written<ClientSecret>;
    async fn methods(&self, customer: &ProviderCustomer) -> Result<Vec<MethodSeen>, ServiceFault>;
    async fn remove_method(&self, method: &ProviderMethod) -> Written<()>;
    async fn money_moves(&self, from: MoveCursor) -> Result<Page<MoneyMove, MoveCursor>, ServiceFault>; // fees, payouts
    fn read_webhook(&self, headers: &WebhookHeaders, body: &[u8], now: Timestamp) -> Result<PaymentNotice, NotGenuine>;
}
pub enum PaymentStart { NeedsClient(ClientSecret), Seen(PaymentSeen) }

/// `SendAccepted` is not "delivered". Delivery arrives later through `read_receipt`.
#[async_trait(?Send)]
pub trait MessageSender {
    fn channel(&self) -> Channel;
    fn allows(&self, purpose: Purpose) -> bool;     // Cloudflare Email answers false for marketing
    async fn send(&self, message: &OutgoingMessage) -> Written<SendAccepted>;
    fn read_receipt(&self, headers: &WebhookHeaders, body: &[u8], now: Timestamp) -> Result<Vec<DeliveryReceipt>, NotGenuine>;
}

#[async_trait(?Send)]
pub trait Audience { // a newsletter tool the company already uses
    async fn put(&self, member: &AudienceMember) -> Written<()>; // consent must be in hand to build the type
    async fn forget(&self, email: &Email) -> Written<()>;
}

#[async_trait(?Send)]
pub trait Calendar { // writes only in a calendar this app created
    async fn ensure_calendar(&self, name: &str) -> Written<OutsideCalendar>;
    async fn put(&self, calendar: &OutsideCalendar, event: &CalendarEvent) -> Written<OutsideEvent>;
    async fn remove(&self, calendar: &OutsideCalendar, event: &OutsideEvent) -> Written<()>;
    async fn busy(&self, between: &Between) -> Result<Vec<Between>, ServiceFault>;
}

#[async_trait(?Send)]
pub trait VideoHost {
    async fn ingest(&self, from: &SignedFileUrl, about: Id<Video>) -> Written<HostVideo>;
    async fn look(&self, video: &HostVideo) -> Result<VideoSeen, ServiceFault>;
    async fn playback(&self, video: &HostVideo, until: Timestamp) -> Result<Playback, ServiceFault>;
    async fn remove(&self, video: &HostVideo) -> Written<()>;
}

#[async_trait(?Send)]
pub trait LiveRooms { // the shape Mat & Maternity uses for workshops
    async fn create(&self, ask: &RoomAsk) -> Written<HostRoom>;
    async fn admit(&self, room: &HostRoom, guest: &RoomGuest) -> Written<RoomPass>;
    async fn close(&self, room: &HostRoom) -> Written<()>;
    async fn visits(&self, room: &HostRoom) -> Result<Vec<RoomVisit>, ServiceFault>;
    async fn forget(&self, room: &HostRoom) -> Written<()>;
}

#[async_trait(?Send)]
pub trait SocialPublisher {
    async fn publish(&self, post: &PostAsk) -> Written<PublishedPost>;
    async fn find(&self, post: &PostAsk) -> Result<Option<PublishedPost>, ServiceFault>; // settles a Maybe
    async fn counts(&self, post: &PublishedPost) -> Result<SocialCounts, ServiceFault>;
    async fn renew(&self) -> Written<SealedCredentials>;
}

#[async_trait(?Send)]
pub trait Files {
    async fn put(&self, key: &FileKey, body: Vec<u8>, about: &FileFacts) -> Result<(), FileFault>;
    async fn get(&self, key: &FileKey) -> Result<Option<Vec<u8>>, FileFault>;
    async fn delete(&self, key: &FileKey) -> Result<(), FileFault>;
    async fn begin_parts(&self, key: &FileKey) -> Result<PartUpload, FileFault>;
    async fn put_part(&self, upload: &PartUpload, number: u16, body: Vec<u8>) -> Result<PartTag, FileFault>;
    async fn finish_parts(&self, upload: &PartUpload, parts: &[PartTag]) -> Result<(), FileFault>;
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
    pub payments: BTreeMap<String, Rc<dyn Payments>>,           // by merchant
    pub senders: BTreeMap<(Channel, Purpose), Rc<dyn MessageSender>>,
    pub calendar: Rc<dyn CalendarFor>, pub video: Rc<dyn VideoHost>, pub live: Rc<dyn LiveRooms>,
    pub social: Rc<dyn SocialFor>, pub files: Rc<dyn Files>, pub sealer: Rc<dyn Sealer>,
    pub clock: Rc<dyn Clock>, pub entropy: Rc<dyn Entropy>,
}
```

Missing settings give a `NotSetUp` adapter that answers `SignIn`, so an instance without video works, and the settings page says what is missing. `DbFault` and `NoAnswer` never reach a client: they become a `Problem` with a reference number.
