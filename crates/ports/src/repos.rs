//! What the commands read and write, as traits, so they never see SQL. `store` has the one
//! implementation; it runs in the Durable Object and, in tests, on rusqlite.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::instance::Brand;
use openmind_core::access::Actor;
use openmind_core::appointment::request::RequestState;
use openmind_core::auto_email::Occasion;
use openmind_core::board::TaskState;
use openmind_core::booking::BookingState;
use openmind_core::business::Business;
use openmind_core::campaign::CampaignState;
use openmind_core::card_account::AccountState;
use openmind_core::connection::OlderClients;
use openmind_core::consent::{ConsentState, Evidence};
use openmind_core::experiment::ExperimentState;
use openmind_core::id::{
    ApiGrant, AppointmentOption, AppointmentRequest, AuthSession, AutoEmail, Booking, Campaign,
    ChangeSet, Channel, ClientForm, ClientLevel, Company as CompanyKind, Connection, CourseRun,
    CustomRole, DeskComputer, Discount, Expense, Experiment, Export, FlagTest, Id, Idea, Import,
    LiveEvent, MarketingPlan, MediaItem, Membership, Merchant, Order, Pass, PayExtra, PayStatement,
    Payment, Person, PersonLevel, Product, Project, Refund, RoleGrant, Series, Service, Session,
    Site, SiteSession, SocialFeed, SocialPost, StandingTime, Studio, Substitution, Tag, Task,
    Video,
};
use openmind_core::linked::{LinkState, LinkedApp};
use openmind_core::locale::Locale;
use openmind_core::money::Currency;
use openmind_core::posting::PostState;
use openmind_core::sign_in::Proof;
use openmind_core::slug::Slug;
use openmind_core::studio::StudioStyle;
use openmind_core::substitute::SubstituteState;
use openmind_core::time_card::WeekState;
use openmind_core::variable::Variable;
use openmind_core::zone::Zone;
use serde::Serialize;

use crate::apart::Numbers;
use crate::database::DbFault;
use openmind_core::outside::Provider;

use crate::effects::{EffectRepo, Notice};

pub mod accounts;
pub mod agents;
pub mod appointments;
pub mod arrivals;
pub mod auto_emails;
pub mod backups;
pub mod balance;
pub mod board;
pub mod board_emails;
pub mod bookings;
pub mod books;
pub mod campaigns;
pub mod card_payments;
pub mod card_readers;
pub mod card_refunds;
pub mod change_sets;
pub mod codes;
pub mod connections;
pub mod consents;
pub mod courses;
pub mod credit;
pub mod desk_computers;
pub mod directory;
pub mod discounts;
pub mod erasing;
pub mod expenses;
pub mod experiments;
pub mod exports;
pub mod factors;
pub mod favorites;
pub mod feeds;
pub mod fees;
pub mod first_steps;
pub mod flag_plans;
pub mod flag_tests;
pub mod flags;
pub mod forms;
pub mod gift_cards;
pub mod history;
pub mod homes;
pub mod imports;
pub mod jobs;
pub mod joining;
pub mod levels;
pub mod linked;
pub mod marketing;
pub mod media;
pub mod memberships;
pub mod moves;
pub mod news;
pub mod notes;
pub mod old_answers;
pub mod old_notices;
pub mod older_browsers;
pub mod online;
pub mod openid;
pub mod orders;
pub mod outside;
pub mod passes;
pub mod pay;
pub mod payment_box;
pub mod people;
pub mod photos;
pub mod places;
pub mod practice;
pub mod products;
pub mod referrals;
pub mod report_emails;
pub mod report_sales;
pub mod reports;
pub mod requests;
pub mod saved_cards;
pub mod schedule;
pub mod services;
pub mod sign_in;
pub mod site_sessions;
pub mod sites;
pub mod standing;
pub mod started;
pub mod substitutes;
pub mod tags;
pub mod team;
pub mod texts;
pub mod time_cards;
pub mod try_out;
pub mod variables;
pub mod videos;
pub mod watch;
pub mod webhooks;

use accounts::AccountRepo;
use agents::AgentRepo;
use appointments::AppointmentRepo;
use arrivals::ArrivalRepo;
use auto_emails::AutoEmailRepo;
use backups::BackupRepo;
use balance::BalanceRepo;
use board::BoardRepo;
use board_emails::BoardEmailRepo;
use bookings::BookingRepo;
use books::BookRepo;
use campaigns::CampaignRepo;
use card_payments::CardPaymentRepo;
use card_readers::CardReaderRepo;
use card_refunds::CardRefundRepo;
use change_sets::ChangeSetRepo;
use codes::CodeRepo;
use connections::ConnectionRepo;
use consents::ConsentRepo;
use courses::CourseRepo;
use credit::CreditRepo;
use desk_computers::DeskComputerRepo;
use directory::DirectoryRepo;
use discounts::DiscountRepo;
use erasing::ErasingRepo;
use expenses::ExpenseRepo;
use experiments::{ExperimentRepo, LinkRepo};
use exports::ExportRepo;
use factors::FactorRepo;
use favorites::FavoriteRepo;
use feeds::FeedRepo;
use fees::FeeRepo;
use first_steps::FirstStepRepo;
use flag_plans::FlagPlanRepo;
use flag_tests::FlagTestRepo;
use flags::FlagRepo;
use forms::FormRepo;
use gift_cards::GiftCardRepo;
use history::HistoryRepo;
use homes::HomeRepo;
use imports::ImportRepo;
use jobs::JobRepo;
use joining::JoiningRepo;
use levels::LevelRepo;
use linked::{AudienceLinkRepo, CalendarLinkRepo, FolderFileRepo, LinkedRepo, OwnCalendarRepo};
use marketing::{MarketingRepo, PostRepo};
use media::{MediaRepo, UploadRepo};
use memberships::MembershipRepo;
use moves::MoveRepo;
use news::NewsRepo;
use notes::NoteRepo;
use old_answers::OldAnswerRepo;
use old_notices::OldNoticeRepo;
use older_browsers::OlderBrowserRepo;
use online::LiveRepo;
use openid::OpenIdRepo;
use orders::OrderRepo;
use outside::OutsideRepo;
use passes::PassRepo;
use pay::PayRepo;
use payment_box::PaymentBoxRepo;
use people::PeopleRepo;
use photos::PhotoRepo;
use places::PlaceRepo;
use practice::PracticeRepo;
use products::ProductRepo;
use referrals::ReferralRepo;
use report_emails::ReportEmailRepo;
use report_sales::ReportSalesRepo;
use reports::ReportRepo;
use requests::RequestRepo;
use saved_cards::SavedCardRepo;
use schedule::ScheduleRepo;
use services::ServiceRepo;
use sign_in::SignInRepo;
use site_sessions::SiteSessionRepo;
use sites::SiteRepo;
use standing::StandingRepo;
use started::StartedRepo;
use substitutes::SubstituteRepo;
use tags::TagRepo;
use team::TeamRepo;
use texts::{TextPurpose, TextRepo};
use time_cards::TimeCardRepo;
use try_out::TryOutRepo;
use variables::VariableRepo;
use videos::VideoRepo;
use watch::WatchRepo;
use webhooks::WebhookRepo;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Keep,
    Undo,
}

/// What to do inside one transaction.
pub type Work<'a, T> = &'a mut dyn FnMut(&dyn Repos) -> Result<T, DbFault>;

/// One company's data.
pub trait Store {
    /// All or nothing. An `Err` or [`Ending::Undo`] leaves everything as it was. `work` is not
    /// async, so nothing can wait for the network inside. It is called once.
    fn change(&self, work: Work<'_, Ending>) -> Result<(), DbFault>;

    /// For questions. Whatever `work` writes is undone.
    fn look(&self, work: Work<'_, ()>) -> Result<(), DbFault>;
}

/// Every repository, for one transaction.
pub trait Repos {
    fn agents(&self) -> &dyn AgentRepo;
    /// The same as what the copy for reports counts with.
    fn numbers(&self) -> &dyn Numbers;
    fn backups(&self) -> &dyn BackupRepo;
    fn change_sets(&self) -> &dyn ChangeSetRepo;
    fn appointments(&self) -> &dyn AppointmentRepo;
    fn courses(&self) -> &dyn CourseRepo;
    fn homes(&self) -> &dyn HomeRepo;
    fn exports(&self) -> &dyn ExportRepo;
    fn practice(&self) -> &dyn PracticeRepo;
    fn old_answers(&self) -> &dyn OldAnswerRepo;
    fn old_notices(&self) -> &dyn OldNoticeRepo;
    fn imports(&self) -> &dyn ImportRepo;
    fn forms(&self) -> &dyn FormRepo;
    fn standing(&self) -> &dyn StandingRepo;
    fn reports(&self) -> &dyn ReportRepo;
    fn report_sales(&self) -> &dyn ReportSalesRepo;
    fn report_emails(&self) -> &dyn ReportEmailRepo;
    fn requests(&self) -> &dyn RequestRepo;
    fn substitutes(&self) -> &dyn SubstituteRepo;
    fn texts(&self) -> &dyn TextRepo;
    fn videos(&self) -> &dyn VideoRepo;
    fn live(&self) -> &dyn LiveRepo;
    fn board(&self) -> &dyn BoardRepo;
    fn board_emails(&self) -> &dyn BoardEmailRepo;
    fn time_cards(&self) -> &dyn TimeCardRepo;
    fn pay(&self) -> &dyn PayRepo;
    fn bookings(&self) -> &dyn BookingRepo;
    fn balance(&self) -> &dyn BalanceRepo;
    fn books(&self) -> &dyn BookRepo;
    fn expenses(&self) -> &dyn ExpenseRepo;
    fn favorites(&self) -> &dyn FavoriteRepo;
    fn company(&self) -> &dyn CompanyRepo;
    fn credit(&self) -> &dyn CreditRepo;
    fn gift_cards(&self) -> &dyn GiftCardRepo;
    fn auto_emails(&self) -> &dyn AutoEmailRepo;
    fn campaigns(&self) -> &dyn CampaignRepo;
    fn codes(&self) -> &dyn CodeRepo;
    fn discounts(&self) -> &dyn DiscountRepo;
    fn older_browsers(&self) -> &dyn OlderBrowserRepo;
    fn first_steps(&self) -> &dyn FirstStepRepo;
    fn started(&self) -> &dyn StartedRepo;
    fn referrals(&self) -> &dyn ReferralRepo;
    fn fees(&self) -> &dyn FeeRepo;
    fn card_payments(&self) -> &dyn CardPaymentRepo;
    fn card_readers(&self) -> &dyn CardReaderRepo;
    fn payment_box(&self) -> &dyn PaymentBoxRepo;
    fn card_refunds(&self) -> &dyn CardRefundRepo;
    fn connections(&self) -> &dyn ConnectionRepo;
    fn consents(&self) -> &dyn ConsentRepo;
    fn desk_computers(&self) -> &dyn DeskComputerRepo;
    fn directory(&self) -> &dyn DirectoryRepo;
    fn effects(&self) -> &dyn EffectRepo;
    fn events(&self) -> &dyn EventRepo;
    fn experiments(&self) -> &dyn ExperimentRepo;
    fn factors(&self) -> &dyn FactorRepo;
    fn jobs(&self) -> &dyn JobRepo;
    fn levels(&self) -> &dyn LevelRepo;
    fn calendar_links(&self) -> &dyn CalendarLinkRepo;
    fn audience_links(&self) -> &dyn AudienceLinkRepo;
    fn folder_files(&self) -> &dyn FolderFileRepo;
    fn linked(&self) -> &dyn LinkedRepo;
    fn own_calendars(&self) -> &dyn OwnCalendarRepo;
    fn links(&self) -> &dyn LinkRepo;
    fn feeds(&self) -> &dyn FeedRepo;
    fn flags(&self) -> &dyn FlagRepo;
    fn flag_plans(&self) -> &dyn FlagPlanRepo;
    fn flag_tests(&self) -> &dyn FlagTestRepo;
    fn arrivals(&self) -> &dyn ArrivalRepo;
    fn marketing(&self) -> &dyn MarketingRepo;
    fn media(&self) -> &dyn MediaRepo;
    fn photos(&self) -> &dyn PhotoRepo;
    fn memberships(&self) -> &dyn MembershipRepo;
    fn news(&self) -> &dyn NewsRepo;
    fn orders(&self) -> &dyn OrderRepo;
    fn outside(&self) -> &dyn OutsideRepo;
    fn passes(&self) -> &dyn PassRepo;
    fn people(&self) -> &dyn PeopleRepo;
    fn places(&self) -> &dyn PlaceRepo;
    fn posts(&self) -> &dyn PostRepo;
    fn receipts(&self) -> &dyn ReceiptRepo;
    fn saved_cards(&self) -> &dyn SavedCardRepo;
    fn schedule(&self) -> &dyn ScheduleRepo;
    fn products(&self) -> &dyn ProductRepo;
    fn services(&self) -> &dyn ServiceRepo;
    fn sign_in(&self) -> &dyn SignInRepo;
    fn sites(&self) -> &dyn SiteRepo;
    fn site_sessions(&self) -> &dyn SiteSessionRepo;
    fn openid(&self) -> &dyn OpenIdRepo;
    fn accounts(&self) -> &dyn AccountRepo;
    fn tags(&self) -> &dyn TagRepo;
    fn notes(&self) -> &dyn NoteRepo;
    fn joining(&self) -> &dyn JoiningRepo;
    fn erasing(&self) -> &dyn ErasingRepo;
    fn history(&self) -> &dyn HistoryRepo;
    fn team(&self) -> &dyn TeamRepo;
    fn uploads(&self) -> &dyn UploadRepo;
    fn moves(&self) -> &dyn MoveRepo;
    fn try_out(&self) -> &dyn TryOutRepo;
    fn variables(&self) -> &dyn VariableRepo;
    fn watch(&self) -> &dyn WatchRepo;
    fn webhooks(&self) -> &dyn WebhookRepo;

    /// Undoes whatever `work` writes, and leaves the rest of the transaction as it is.
    fn aside(&self, work: Work<'_, ()>) -> Result<(), DbFault>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Yes,
    SomeoneElseChangedIt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Company {
    pub name: String,
    pub default_locale: Locale,
    pub brand: Brand,
    pub version: u32,
}

/// What the first set-up makes: the company, who takes its money, and its first studio.
#[derive(Clone, Debug)]
pub struct NewCompany {
    pub company: Id<CompanyKind>,
    pub merchant: Id<Merchant>,
    pub studio: Id<Studio>,
    pub name: String,
    pub studio_name: String,
    pub studio_slug: Slug,
    pub studio_style: StudioStyle,
    pub locale: Locale,
    pub time_zone: Zone,
    pub currency: Currency,
}

pub trait CompanyRepo {
    /// Fails if there is a company already.
    fn found(&self, new: &NewCompany, at: Timestamp) -> Result<(), DbFault>;
    /// `None` until the set-up is finished.
    fn get(&self) -> Result<Option<Company>, DbFault>;
    /// What it is called at services that several companies share.
    fn id(&self) -> Result<String, DbFault>;
    /// The languages of its studios, each one once.
    fn studio_locales(&self) -> Result<Vec<Locale>, DbFault>;
    /// The clock of what belongs to no studio: that of the first merchant.
    fn time_zone(&self) -> Result<Zone, DbFault>;
    fn has_studio(&self, studio: &Id<Studio>) -> Result<bool, DbFault>;
    /// Where its pages are, such as `https://studio.example`, for what is sent when nobody asks.
    /// `None` until an owner or an admin changed something there.
    fn address(&self) -> Result<Option<String>, DbFault>;
    fn set_address(&self, origin: &str) -> Result<(), DbFault>;
    /// Writes only if the version is still `company.version`, and adds one to it.
    fn change(&self, company: &Company) -> Result<Saved, DbFault>;
}

/// What happened, with ids and codes only. Never a name or an address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind")]
pub enum DomainEvent {
    CompanyFounded {
        company: Id<CompanyKind>,
    },
    CompanyChanged {
        version: u32,
    },
    PersonJoined {
        person: Id<Person>,
    },
    PersonChanged {
        person: Id<Person>,
    },
    SignedIn {
        person: Id<Person>,
        session: Id<AuthSession>,
        proof: Proof,
    },
    SessionEnded {
        person: Id<Person>,
        session: Id<AuthSession>,
    },
    DeskComputerChanged {
        computer: Id<DeskComputer>,
        change: DeskComputerChange,
    },
    SignInProviderSet {
        provider: Provider,
    },
    SignInProviderRemoved {
        provider: Provider,
    },
    /// Set or removed. The value itself stands nowhere here.
    VariableChanged {
        variable: Variable,
        /// Such as `test/pr-12`.
        place: String,
    },
    /// Made or taken away.
    TestKeyChanged,
    CardAccountMoved {
        merchant: Id<Merchant>,
        to: AccountState,
    },
    /// An app was connected, or its connection changed.
    LinkMoved {
        connection: Id<Connection>,
        app: LinkedApp,
        to: LinkState,
    },
    CustomRoleSaved {
        role: Id<CustomRole>,
    },
    CustomRoleArchived {
        role: Id<CustomRole>,
    },
    RoleGiven {
        person: Id<Person>,
        grant: Id<RoleGrant>,
    },
    RoleTaken {
        person: Id<Person>,
        grant: Id<RoleGrant>,
    },
    /// The studio, one of its locations or one of its rooms.
    StudioChanged {
        studio: Id<Studio>,
    },
    StudioOpened {
        studio: Id<Studio>,
    },
    StudioClosed {
        studio: Id<Studio>,
    },
    CourseChanged {
        course: Id<CourseRun>,
    },
    CourseJoined {
        person: Id<Person>,
        course: Id<CourseRun>,
    },
    CourseLeft {
        person: Id<Person>,
        course: Id<CourseRun>,
    },
    FormChanged {
        form: Id<ClientForm>,
    },
    /// Signed, or signed on paper.
    FormSigned {
        person: Id<Person>,
        form: Id<ClientForm>,
    },
    /// Pages of a form on paper were kept.
    FormScanned {
        person: Id<Person>,
        form: Id<ClientForm>,
    },
    /// It was noted as signed on paper, and was not.
    FormNotSigned {
        person: Id<Person>,
        form: Id<ClientForm>,
    },
    FormScanRemoved {
        person: Id<Person>,
        form: Id<ClientForm>,
    },
    ServiceChanged {
        service: Id<Service>,
    },
    PersonArchived {
        person: Id<Person>,
    },
    PersonRestored {
        person: Id<Person>,
    },
    /// Their record was erased, and only a blank one stands in its place.
    PersonErased {
        person: Id<Person>,
    },
    ContactsChanged {
        person: Id<Person>,
    },
    GuardiansChanged {
        person: Id<Person>,
    },
    SessionPlanned {
        session: Id<Session>,
    },
    SessionChanged {
        session: Id<Session>,
    },
    SessionOpened {
        session: Id<Session>,
    },
    SessionCancelled {
        session: Id<Session>,
    },
    SeriesStarted {
        series: Id<Series>,
    },
    SeriesEnded {
        series: Id<Series>,
    },
    SessionNotMade {
        series: Id<Series>,
        day: Date,
    },
    InstructorChanged {
        person: Id<Person>,
    },
    TagsChanged,
    /// Its lanes, or its kinds of task.
    BoardChanged,
    /// Also when it is new.
    ProjectChanged {
        project: Id<Project>,
    },
    /// Also when it is new, or when someone said something about it.
    TaskChanged {
        task: Id<Task>,
        state: TaskState,
    },
    /// A week of a person: its lines, or whether it was sent, approved or given back.
    TimeCardChanged {
        person: Id<Person>,
        studio: Id<Studio>,
        monday: Date,
        state: WeekState,
    },
    /// How much someone should work there.
    HourLimitsSet {
        person: Id<Person>,
        studio: Id<Studio>,
    },
    PayPeriodSet {
        studio: Id<Studio>,
    },
    /// Another record of the same person went into this one.
    RecordsJoined {
        person: Id<Person>,
        other: Id<Person>,
    },
    /// Something that staff wrote about them.
    NotesChanged {
        person: Id<Person>,
    },
    /// What was agreed with someone, or for how long.
    PayTermsChanged {
        person: Id<Person>,
        studio: Id<Studio>,
    },
    /// Something was added to what someone is owed, or taken away.
    PayExtraChanged {
        person: Id<Person>,
        studio: Id<Studio>,
        extra: Id<PayExtra>,
    },
    /// The statement of the pay period that begins on this day waits, or goes on.
    PayHeld {
        person: Id<Person>,
        studio: Id<Studio>,
        from: Date,
        is_held: bool,
    },
    PayReleased {
        person: Id<Person>,
        statement: Id<PayStatement>,
    },
    /// Or not after all.
    PayPaid {
        person: Id<Person>,
        statement: Id<PayStatement>,
        is_paid: bool,
    },
    PersonTagged {
        person: Id<Person>,
        tag: Id<Tag>,
    },
    PersonUntagged {
        person: Id<Person>,
        tag: Id<Tag>,
    },
    ClientLevelsChanged,
    WentLive {
        merchant: Id<Merchant>,
    },
    /// Someone takes everything along.
    ExportStarted {
        export: Id<Export>,
    },
    /// One line of business runs here from now on.
    LineMoved {
        merchant: Id<Merchant>,
        line: Business,
    },
    /// Something of it is done, or a person has to look at it.
    ImportMoved {
        import: Id<Import>,
    },
    /// Where a move of the company stands changed.
    MoveChanged,
    /// Also when it is new.
    BookingMoved {
        booking: Id<Booking>,
        session: Id<Session>,
        to: BookingState,
    },
    PassUsed {
        pass: Id<Pass>,
        booking: Id<Booking>,
    },
    PassUseReturned {
        pass: Id<Pass>,
        booking: Id<Booking>,
    },
    /// The visit took place or is lost, so what was paid for it is earned.
    PassUseFinal {
        pass: Id<Pass>,
        booking: Id<Booking>,
    },
    /// It was final, and is given back after all.
    PassUseUndone {
        pass: Id<Pass>,
        booking: Id<Booking>,
    },
    /// Something that staff did, or time.
    PassChanged {
        pass: Id<Pass>,
        what: PassChange,
    },
    PassExtended {
        pass: Id<Pass>,
        until: Date,
    },
    OrderPaid {
        order: Id<Order>,
    },
    MembershipChanged {
        membership: Id<Membership>,
        what: MembershipChange,
    },
    /// It was paid by card when it could not be given any more, so the money goes back.
    OrderSentBack {
        order: Id<Order>,
    },
    /// Some or all of the money went back, or is on its way.
    OrderRefunded {
        order: Id<Order>,
        refund: Id<Refund>,
    },
    /// The money of a refund did not arrive, so the studio has it still.
    RefundFailed {
        order: Id<Order>,
        refund: Id<Refund>,
    },
    /// Staff say that a client made good what their bank took back.
    DisputeSettled {
        order: Id<Order>,
        payment: Id<Payment>,
    },
    AppointmentOptionChanged {
        option: Id<AppointmentOption>,
    },
    StandingStarted {
        standing: Id<StandingTime>,
    },
    StandingEnded {
        standing: Id<StandingTime>,
    },
    /// On this day it cannot be, so the client has to choose another time.
    StandingNotMade {
        standing: Id<StandingTime>,
        day: Date,
    },
    /// Someone is looked for, was found, or is not looked for any more.
    SubstituteMoved {
        substitution: Id<Substitution>,
        to: SubstituteState,
    },
    RequestMoved {
        request: Id<AppointmentRequest>,
        to: RequestState,
    },
    /// Their hours, or how they want to be booked.
    BookableTimesChanged {
        person: Id<Person>,
    },
    /// What it is, or what it costs.
    ProductChanged {
        product: Id<Product>,
    },
    /// What a client has to spend.
    CreditChanged {
        person: Id<Person>,
    },
    /// A code, or when it works.
    DiscountChanged {
        discount: Id<Discount>,
    },
    /// What a client gets for bringing a friend.
    ReferralOfferChanged {
        merchant: Id<Merchant>,
    },
    /// Whether they are warned or refused, when a quantum computer could open their connection later.
    OlderClientsSet {
        clients: OlderClients,
    },
    /// They have a code to pass on.
    StartedReferring {
        person: Id<Person>,
    },
    TaxRatesChanged {
        merchant: Id<Merchant>,
    },
    BooksClosed {
        merchant: Id<Merchant>,
        through: Date,
    },
    /// Something that was spent was written down, or taken back.
    ExpenseChanged {
        merchant: Id<Merchant>,
        expense: Id<Expense>,
    },
    ChannelChanged {
        channel: Id<Channel>,
    },
    MarketingPlanChanged {
        plan: Id<MarketingPlan>,
    },
    ShortLinkChanged {
        code: String,
    },
    FeedChanged {
        feed: Id<SocialFeed>,
    },
    /// Which servers are told what happens.
    WebhooksChanged,
    /// Cards, emails or texts do not work, or work again, because of the service behind them.
    OutageChanged {
        lanes: &'static str,
        is_over: bool,
    },
    /// Which addresses it has, or what is allowed there. Also when it is new.
    SiteChanged {
        site: Id<Site>,
    },
    SignedInOnSite {
        person: Id<Person>,
        site: Id<Site>,
        session: Id<SiteSession>,
    },
    SiteSessionEnded {
        person: Id<Person>,
        session: Id<SiteSession>,
    },
    SiteRemoved {
        site: Id<Site>,
    },
    /// The flag itself, or how it decides somewhere.
    FlagChanged {
        flag: String,
    },
    MetricChanged {
        metric: String,
    },
    FlagTestChanged {
        test: Id<FlagTest>,
    },
    FlagSegmentChanged {
        segment: String,
    },
    ExperimentChanged {
        experiment: Id<Experiment>,
        state: ExperimentState,
    },
    MediaChanged {
        media: Id<MediaItem>,
    },
    IdeaChanged {
        idea: Id<Idea>,
    },
    PostChanged {
        post: Id<SocialPost>,
        state: PostState,
    },
    CampaignChanged {
        campaign: Id<Campaign>,
        state: CampaignState,
    },
    AutoEmailChanged {
        studio: Id<Studio>,
        occasion: Occasion,
        is_on: bool,
    },
    /// Someone answered to one that they got.
    AutoEmailAnswered {
        email: Id<AutoEmail>,
    },
    /// What they said to marketing email, and how we know.
    ConsentChanged {
        person: Id<Person>,
        state: ConsentState,
        evidence: Evidence,
    },
    /// The same for texts about what they booked, or for news by text.
    TextConsentChanged {
        person: Id<Person>,
        purpose: TextPurpose,
        state: ConsentState,
        evidence: Evidence,
    },
    TextAccountMoved {
        merchant: Id<Merchant>,
        to: AccountState,
    },
    /// Its words, who may watch, or how far it has got.
    VideoChanged {
        video: Id<Video>,
    },
    /// What a new video begins with.
    VideosChanged,
    /// It was planned, changed or stopped, or its room is there or closed.
    LiveEventChanged {
        live_event: Id<LiveEvent>,
    },
    /// Someone signed up, or can't come after all.
    LiveGuestsChanged {
        live_event: Id<LiveEvent>,
    },
    TextLimitSet {
        merchant: Id<Merchant>,
        monthly_parts: u32,
    },
    ClientLevelGiven {
        person: Id<Person>,
        level: Id<ClientLevel>,
    },
    ClientLevelEnded {
        person: Id<Person>,
        held: Id<PersonLevel>,
    },
    AgentAllowed {
        person: Id<Person>,
        grant: Id<ApiGrant>,
    },
    AgentStopped {
        person: Id<Person>,
        grant: Id<ApiGrant>,
    },
    ProgramsChanged,
    BackupsChanged,
    ChangesProposed {
        set: Id<ChangeSet>,
    },
    ChangesApplied {
        set: Id<ChangeSet>,
    },
    ChangesRefused {
        set: Id<ChangeSet>,
    },
    SignInBlocked {
        person: Id<Person>,
    },
    SignInAllowed {
        person: Id<Person>,
    },
    SignInWaysChanged {
        person: Id<Person>,
        notice: Notice,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeskComputerChange {
    Added,
    Changed,
    /// Too many wrong PINs.
    Shut,
    Opened,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PassChange {
    Given,
    Visits,
    Frozen,
    Unfrozen,
    /// Taken away by staff.
    Ended,
    /// Its last day is over.
    RanOut,
    /// Its last day moved after it had run out.
    BackAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MembershipChange {
    Joined,
    /// A new period began, and it is owed or free.
    Billed,
    Paid,
    /// Nobody paid in time, so its passes stand still.
    PastDue,
    /// Nobody has to pay for a period any more.
    Waived,
    /// Billing waits for a person to look at it.
    Held,
    FreezePlanned,
    Frozen,
    Unfrozen,
    /// It has a last day now.
    Leaving,
    /// The member stays after all.
    Stays,
    Ended,
}

/// One line for each kind of thing: its name, the field with its id, and the events about it.
macro_rules! subjects {
    ($event:expr, {
        $($kind:ident $id:ident: $($about:ident)|+;)+
    }, company: $($company:ident)|+) => {
        match $event {
            $($(DomainEvent::$about { $id, .. })|+ => (stringify!($kind), $id.as_str()),)+
            $(DomainEvent::$company { .. })|+ => ("company", "company"),
        }
    };
}

impl DomainEvent {
    /// The kind and id of what the event is about.
    pub fn subject(&self) -> (&'static str, &str) {
        subjects!(self, {
            connection connection: LinkMoved;
            desk_computer computer: DeskComputerChanged;
            custom_role role: CustomRoleSaved | CustomRoleArchived;
            studio studio: StudioChanged | StudioOpened | StudioClosed | PayPeriodSet
                | AutoEmailChanged;
            appointment_option option: AppointmentOptionChanged;
            appointment_request request: RequestMoved;
            substitution substitution: SubstituteMoved;
            standing_time standing: StandingStarted | StandingEnded | StandingNotMade;
            product product: ProductChanged;
            discount discount: DiscountChanged;
            merchant merchant: BooksClosed | ExpenseChanged | TaxRatesChanged | ReferralOfferChanged | WentLive | LineMoved
                | CardAccountMoved | TextAccountMoved | TextLimitSet;
            video video: VideoChanged;
            live_event live_event: LiveEventChanged | LiveGuestsChanged;
            import import: ImportMoved;
            export export: ExportStarted;
            session session: SessionPlanned | SessionChanged | SessionOpened | SessionCancelled;
            booking booking: BookingMoved;
            order order: OrderPaid | OrderSentBack | OrderRefunded | RefundFailed
                | DisputeSettled;
            membership membership: MembershipChanged;
            pass pass: PassUsed | PassUseReturned | PassUseFinal | PassUseUndone | PassExtended
                | PassChanged;
            series series: SeriesStarted | SeriesEnded | SessionNotMade;
            change_set set: ChangesProposed | ChangesApplied | ChangesRefused;
            service service: ServiceChanged;
            course course: CourseChanged;
            form form: FormChanged;
            channel channel: ChannelChanged;
            marketing_plan plan: MarketingPlanChanged;
            short_link code: ShortLinkChanged;
            feed feed: FeedChanged;
            site site: SiteChanged | SiteRemoved;
            flag flag: FlagChanged;
            flag_segment segment: FlagSegmentChanged;
            metric metric: MetricChanged;
            flag_test test: FlagTestChanged;
            experiment experiment: ExperimentChanged;
            media media: MediaChanged;
            idea idea: IdeaChanged;
            project project: ProjectChanged;
            task task: TaskChanged;
            post post: PostChanged;
            campaign campaign: CampaignChanged;
            auto_email email: AutoEmailAnswered;
            person person: PersonJoined | PersonChanged | CreditChanged | StartedReferring | PersonArchived | PersonRestored
                | PersonErased
                | PersonTagged | NotesChanged | RecordsJoined | PersonUntagged | ConsentChanged | TextConsentChanged | ContactsChanged | GuardiansChanged
                | FormSigned | FormScanned | FormScanRemoved | FormNotSigned | CourseJoined | CourseLeft | InstructorChanged | BookableTimesChanged
                | TimeCardChanged | HourLimitsSet | PayTermsChanged | PayExtraChanged | PayHeld | PayReleased | PayPaid
                | RoleGiven | RoleTaken | ClientLevelGiven | ClientLevelEnded
                | AgentAllowed | AgentStopped | SignedIn | SessionEnded | SignInWaysChanged | SignInBlocked | SignInAllowed
                | SignedInOnSite | SiteSessionEnded;
        }, company: CompanyFounded | CompanyChanged | ClientLevelsChanged | TagsChanged | BoardChanged
            | ProgramsChanged | BackupsChanged | SignInProviderSet | SignInProviderRemoved
            | VariableChanged | TestKeyChanged | WebhooksChanged | VideosChanged | MoveChanged
            | OlderClientsSet | OutageChanged)
    }
}

/// A kept event, as far as live updates need it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Happened {
    pub seq: i64,
    pub kind: String,
    pub subject_kind: String,
    pub subject_id: String,
    /// The sign-in it is about, if it is about one.
    pub session: Option<String>,
    /// Whose booking or pass it is about, or whose record went into another.
    pub owner: Option<String>,
}

pub trait EventRepo {
    fn add(&self, event: &DomainEvent, by: &Actor, at: Timestamp) -> Result<(), DbFault>;
    /// The number of the last one, or 0.
    fn newest(&self) -> Result<i64, DbFault>;
    fn since(&self, seq: i64) -> Result<Vec<Happened>, DbFault>;
}

/// The proof that a command ran, and its answer, for when the same request comes again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub command: String,
    pub request_hash: String,
    pub answer_json: String,
}

/// Whose key it is: two people may send the same one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiptKey {
    pub actor: String,
    pub idempotency_key: String,
}

pub trait ReceiptRepo {
    fn find(&self, key: &ReceiptKey) -> Result<Option<Receipt>, DbFault>;
    fn keep(&self, key: &ReceiptKey, receipt: &Receipt, at: Timestamp) -> Result<(), DbFault>;
    /// Deletes the answers older than this, because they may name people.
    fn forget(&self, before: Timestamp, most: u32) -> Result<u64, DbFault>;
}
