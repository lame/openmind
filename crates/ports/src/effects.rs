//! What Openmind asks the outside world to do. Each wish is saved in the same transaction as the
//! change that needs it, and carried out afterwards. So a crash loses neither.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::auto_email::Occasion;
use openmind_core::id::{
    AppointmentRequest, AutoEmail, Booking, Campaign, Challenge, Connection, EffectRow, Experiment,
    FlagTest, Id, LiveEvent, LiveGuest, Merchant, Order, Payment, PaymentMethod, Person, Refund,
    Site, SocialPost, StoredFile, Studio, Substitution, Task, Video, WebhookTarget,
};
use openmind_core::linked::AppProvider;
use openmind_core::online::LiveLetter;
use openmind_core::texting::TextKind;
use serde::{Deserialize, Serialize};

use crate::database::DbFault;
use crate::service::ServiceFault;

/// Ids only: the handler reads the facts when it runs, so it acts on what is true then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "about")]
pub enum Effect {
    SendSignInCode(Id<Challenge>),
    /// The same for a website of the studio.
    SendSiteCode(Id<Challenge>),
    /// A code that proves a new address of someone who is signed in.
    SendAddressCode(Id<Challenge>),
    /// A code that lets a saved card pay one order on a website.
    SendCardCode(Id<Challenge>),
    /// Tells a person that someone, they hope they themselves, changed how they sign in.
    SendNotice {
        person: Id<Person>,
        notice: Notice,
    },
    /// The same to the address from before, sealed.
    SendLastNotice {
        person: Id<Person>,
        address: String,
        /// Read when it was still theirs.
        language: Option<String>,
        notice: Notice,
    },
    /// Deletes the bytes of a file that nothing shows any more.
    DeleteFile {
        file: Id<StoredFile>,
        parts: u32,
    },
    /// Deletes what came of a clip, if the rest never did.
    GiveUpClip(Id<StoredFile>),
    /// Deletes the marks of the visitors of a test that has ended.
    ForgetVisitors(Id<Experiment>),
    /// Tells a person that it is time to post by hand, if this is still the time of the post.
    RemindToPost {
        post: Id<SocialPost>,
        at: Timestamp,
    },
    /// Tells someone who answers for a flag what a test did to it by itself.
    TellOfFlag {
        test: Id<FlagTest>,
        person: Id<Person>,
    },
    /// Sends the next few emails of an approved campaign.
    SendCampaign {
        campaign: Id<Campaign>,
        /// The time it was approved for.
        at: Timestamp,
        batch: u32,
    },
    /// Sends one of the emails that send themselves, if it is still true.
    SendAutoEmail(Id<AutoEmail>),
    /// Sends a test of an email, as it was saved, to the person who asked for it and to nobody
    /// else.
    SendTestEmail {
        person: Id<Person>,
        email: TestedEmail,
        language: String,
        origin: String,
    },
    /// Tells a person all the news about bookings that waits for them.
    TellOfBookings(Id<Person>),
    /// Reminds of a visit, if it still begins then.
    RemindOfVisit {
        booking: Id<Booking>,
        starts_at: Timestamp,
        /// When they wanted it. If they want another time by now, that is another reminder.
        at: Timestamp,
    },
    /// Tells someone what became of a request for a private session, if it is still so.
    TellOfRequest {
        person: Id<Person>,
        request: Id<AppointmentRequest>,
        /// Of the answer. Empty for a request that waits for one, however it changed since then.
        version: Option<u32>,
    },
    /// Tells someone how it stands with a substitute for a class, if it is still so.
    TellOfSubstitute {
        person: Id<Person>,
        substitution: Id<Substitution>,
        news: SubstituteNews,
    },
    /// Tells someone what of their tasks is due, on the morning of this day.
    SendTaskDay {
        studio: Id<Studio>,
        person: Id<Person>,
        day: Date,
    },
    /// Tells someone who leads how the week of everyone looks, on its Monday.
    SendTeamWeek {
        studio: Id<Studio>,
        person: Id<Person>,
        monday: Date,
    },
    /// Tells someone who leads that a task did not fit its week.
    TellOfPutOff {
        task: Id<Task>,
        person: Id<Person>,
        at: Timestamp,
    },
    /// Tells someone who leads that a week is longer than the longest one should be.
    TellOfLongWeek {
        studio: Id<Studio>,
        /// Whose week it is.
        worker: Id<Person>,
        monday: Date,
        person: Id<Person>,
    },
    /// Sends a text beside an email, if they still want them and it is still so.
    SendText {
        person: Id<Person>,
        merchant: Id<Merchant>,
        about: TextAbout,
    },
    /// Sends the buyer the receipt of an order, or tells them of money that went back.
    SendReceipt {
        order: Id<Order>,
        refund: Option<Id<Refund>>,
    },
    /// Sends someone the bill of a private session, or reminds of it, while it is not paid.
    TellOfBill {
        order: Id<Order>,
        /// 0 for the bill itself.
        nth: u8,
    },
    /// Asks a member who came from another system for a card, unless we have one by now.
    RemindOfCard {
        person: Id<Person>,
        merchant: Id<Merchant>,
        /// The page where a card is saved.
        page: String,
    },
    /// Sends someone the numbers of their last week or month, up to this day.
    SendNumbers {
        person: Id<Person>,
        until: Date,
    },
    /// Tells an owner that the installation needs a person, or that this is over.
    TellOfTrouble {
        person: Id<Person>,
        /// When this was decided. If there is other news by now, there is another email.
        at: Timestamp,
    },
    /// Asks a provider to send its news of payments to this address of ours.
    SetUpCardAccount {
        connection: Id<Connection>,
        address: String,
        /// Also when a secret is already kept, as after a move to a new address.
        #[serde(default)]
        also_with_secret: bool,
    },
    /// Asks the provider about a payment by card, and does what the answer calls for. One with a
    /// number comes back until the payment is over.
    FollowPayment {
        payment: Id<Payment>,
        asked: Option<u32>,
    },
    /// Asks the provider which cards of a person it keeps.
    ReadCards {
        person: Id<Person>,
        merchant: Id<Merchant>,
    },
    /// Asks the provider what came into the balance of an account, and what left it.
    ReadBalance(Id<Connection>),
    /// Brings what a connected app holds closer to what the studio has here, some of it at a time.
    CatchUpApp(Id<Connection>),
    /// Gives back what an account at a provider allowed us. The key stays with the connection until
    /// then, and nowhere else.
    GiveBackAccess {
        connection: Id<Connection>,
        provider: AppProvider,
    },
    /// Asks every service that still holds something of an erased person to delete it.
    EraseOutside {
        person: Id<Person>,
    },
    /// Asks the provider to forget a card.
    RemoveCard(Id<PaymentMethod>),
    /// Starts the build of a website, because something changed that it shows.
    RebuildSite(Id<Site>),
    /// Asks how a video is doing, and sees that it plays only for whoever may watch.
    FollowVideo {
        video: Id<Video>,
        asked: u32,
    },
    /// Deletes one at the service that keeps it.
    RemoveVideo(Id<Video>),
    /// What the room of a webinar or a meeting needs.
    TendLiveRoom {
        event: Id<LiveEvent>,
        work: RoomWork,
    },
    /// An email about one of these.
    SendLive(LiveMail),
    /// Tells a server of the studio's what it has not heard yet.
    TellServer(Id<WebhookTarget>),
    /// Asks the provider to pay money back, and then what became of it, in the same way.
    FollowRefund {
        refund: Id<Refund>,
        asked: Option<u32>,
    },
    /// Tells the old side of a move that this one now works, so it may be deleted.
    TellOldSide {
        address: String,
    },
}

/// Which email a test is of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "about")]
pub enum TestedEmail {
    Campaign(Id<Campaign>),
    Auto {
        studio: Id<Studio>,
        occasion: Occasion,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum TextAbout {
    /// That they get texts from now on, and how to end them.
    Welcome {
        /// When they said yes. A later yes brings one of its own.
        since: Timestamp,
    },
    Visit {
        booking: Id<Booking>,
        news: TextKind,
        starts_at: Timestamp,
        /// How many other pieces of news are in the same email.
        more: usize,
    },
    /// Whether they can give a class for someone else.
    Substitute {
        substitution: Id<Substitution>,
        version: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomWork {
    Make,
    /// Sends home whoever is still in it, if it is over.
    Close,
    /// Reads who came, and settles who gets what was promised.
    Count {
        asked: u32,
    },
    /// Forgets who the guests were, some of them at a time.
    Forget {
        asked: u32,
    },
    /// Closes a room that is not that of the event any more.
    Leave {
        place: String,
        room: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveMail {
    /// To a guest of a webinar, if it is still so.
    Letter {
        guest: Id<LiveGuest>,
        letter: LiveLetter,
        /// When the webinar starts. If that is another time by now, there is another email.
        starts_at: Timestamp,
    },
    /// Tells someone from the team how many come, or came.
    Note {
        event: Id<LiveEvent>,
        person: Id<Person>,
        starts_at: Timestamp,
        is_over: bool,
    },
    /// The link of a meeting, to someone whom its host invited.
    Invite {
        event: Id<LiveEvent>,
        /// Theirs, sealed. It stands nowhere else.
        address: String,
        /// Of the letter.
        language: String,
    },
}

/// What someone hears about a class that needs someone else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubstituteNews {
    /// Whether they can give it.
    Asked,
    /// For managers: someone said yes, and waits for them.
    Waiting,
    /// For managers: nobody has said yes, and it is not long until then.
    NobodyYet,
    /// They give it now.
    Yours,
    /// Someone else gives the class that was theirs, or for which they asked.
    Found,
    /// They said yes, and are not needed after all.
    NotNeeded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    PasswordChanged,
    SecondFactorAdded,
    SecondFactorRemoved,
    PasskeyAdded,
    PasskeyRemoved,
    /// Written down by staff.
    EmailAdded,
    /// By staff too.
    EmailRemoved,
    /// Staff chose another one for all that is sent.
    MainEmailChanged,
    /// Staff made one record of two.
    RecordsJoined,
    /// Staff let them sign in with a new address, and their cards were forgotten.
    LetIn,
    /// They got their first role or became an owner, and only the address that was named with it opens the account.
    WorksHere,
    /// Staff let someone book or pay for them.
    GuardianSet,
    /// Staff let one more person look after someone whom they look after.
    GuardianAdded,
    /// Staff let them book or pay for someone.
    LooksAfter,
    /// Staff ended it, or their role ended, and this with it.
    LooksAfterNoMore,
    /// Staff took all of them away, for someone who had lost them.
    SecondFactorReset,
    /// By the person, and proven.
    OwnEmailAdded,
    OwnEmailRemoved,
    OwnMainEmailChanged,
    /// They came from another service, and it opens their account from now on.
    ServiceAdded,
    ServiceRemoved,
    RecoveryCodesRenewed,
    RecoveryCodeUsed,
    DeskPinSet,
    /// A program or an API key acts for them from now on.
    ProgramAllowed,
    Card(CardNews),
    /// An owner made a ticket to move the studio.
    MoveTicketMade,
    /// Someone took the ticket, at this address.
    MoveTicketTaken {
        address: String,
    },
}

/// What someone hears about the card their membership is charged to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardNews {
    /// It is tried again.
    Declined,
    /// It is not tried again.
    DeclinedTooOften,
    DeclinedForGood,
    /// The bank wants them to confirm it.
    BankAsks,
    /// There is a bill, and no card to charge it to.
    NoCard,
    /// Nobody paid in time, with or without a card.
    StandsStill,
    /// Nobody paid in time, and they were leaving.
    EndedUnpaid,
}

impl Effect {
    /// The name in the `kind` column.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::SendSignInCode(_) => "SendSignInCode",
            Self::SendSiteCode(_) => "SendSiteCode",
            Self::SendAddressCode(_) => "SendAddressCode",
            Self::SendCardCode(_) => "SendCardCode",
            Self::SendNotice { .. } => "SendNotice",
            Self::SendLastNotice { .. } => "SendLastNotice",
            Self::DeleteFile { .. } => "DeleteFile",
            Self::GiveUpClip(_) => "GiveUpClip",
            Self::ForgetVisitors(_) => "ForgetVisitors",
            Self::RemindToPost { .. } => "RemindToPost",
            Self::TellOfFlag { .. } => "TellOfFlag",
            Self::SendCampaign { .. } => "SendCampaign",
            Self::SendAutoEmail(_) => "SendAutoEmail",
            Self::SendTestEmail { .. } => "SendTestEmail",
            Self::TellOfBookings(_) => "TellOfBookings",
            Self::RemindOfVisit { .. } => "RemindOfVisit",
            Self::TellOfRequest { .. } => "TellOfRequest",
            Self::TellOfSubstitute { .. } => "TellOfSubstitute",
            Self::SendTaskDay { .. } => "SendTaskDay",
            Self::SendTeamWeek { .. } => "SendTeamWeek",
            Self::TellOfPutOff { .. } => "TellOfPutOff",
            Self::TellOfLongWeek { .. } => "TellOfLongWeek",
            Self::SendText { .. } => "SendText",
            Self::SendReceipt { .. } => "SendReceipt",
            Self::TellOfBill { .. } => "TellOfBill",
            Self::RemindOfCard { .. } => "RemindOfCard",
            Self::SendNumbers { .. } => "SendNumbers",
            Self::TellOfTrouble { .. } => "TellOfTrouble",
            Self::SetUpCardAccount { .. } => "SetUpCardAccount",
            Self::FollowPayment { .. } => "FollowPayment",
            Self::FollowRefund { .. } => "FollowRefund",
            Self::TellOldSide { .. } => "TellOldSide",
            Self::ReadBalance(_) => "ReadBalance",
            Self::ReadCards { .. } => "ReadCards",
            Self::EraseOutside { .. } => "EraseOutside",
            Self::RemoveCard(_) => "RemoveCard",
            Self::RebuildSite(_) => "RebuildSite",
            Self::CatchUpApp(_) => "CatchUpApp",
            Self::GiveBackAccess { .. } => "GiveBackAccess",
            Self::TellServer(_) => "TellServer",
            Self::FollowVideo { .. } => "FollowVideo",
            Self::RemoveVideo(_) => "RemoveVideo",
            Self::TendLiveRoom { .. } => "TendLiveRoom",
            Self::SendLive(_) => "SendLive",
        }
    }
}

/// So far every effect may run twice without harm. The first that may not brings `repeat`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEffect {
    pub id: Id<EffectRow>,
    pub effect: Effect,
    /// Adding the same key again keeps the first.
    pub once_key: String,
    /// The one outside thing it changes. Effects of one lane run one after the other.
    pub lane: String,
    /// It waits until this merchant is live. `None`: work for the company itself.
    pub merchant: Option<Id<Merchant>>,
    pub run_after: Timestamp,
    pub give_up_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimedEffect {
    pub id: Id<EffectRow>,
    pub effect: Effect,
    /// 1 for the first.
    pub attempt: u32,
    pub give_up_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectResult {
    Done,
    TryAgain {
        at: Timestamp,
        fault: ServiceFault,
    },
    /// It did not work, and another one is planned in its place already.
    Replaced(ServiceFault),
    /// A person must act first, such as to connect a service.
    NeedsPerson(ServiceFault),
    Failed(ServiceFault),
    /// No longer true or no longer wanted.
    Dropped,
}

/// What starts the lane of each connected app, and of each website of the studio's own.
pub const APP_LANE: &str = "connection:";

/// What belongs to others can be slow or down, and nothing else may wait for it. So what goes to one
/// kind of service runs beside what goes to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lanes {
    /// Connected apps, and websites of the studio's own.
    Apps,
    /// Emails that people asked for or wait for, such as a code to sign in with.
    Mail,
    /// News and offers, which go through a service of their own.
    Marketing,
    Texts,
    /// Payments, refunds and saved cards.
    Cards,
    /// Files, videos, live rooms and the rest.
    Others,
}

impl Lanes {
    /// Those that no connected app has a part in.
    pub const OWN: [Self; 5] = [
        Self::Mail,
        Self::Cards,
        Self::Texts,
        Self::Marketing,
        Self::Others,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Apps => "apps",
            Self::Mail => "mail",
            Self::Marketing => "marketing",
            Self::Texts => "texts",
            Self::Cards => "cards",
            Self::Others => "others",
        }
    }

    /// Whether all of it goes to one service, so that a fault of one tells of the others.
    pub const fn is_one_service(self) -> bool {
        match self {
            Self::Mail | Self::Marketing | Self::Texts | Self::Cards => true,
            Self::Apps | Self::Others => false,
        }
    }
}

/// A service that gives no good answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TroubleRow {
    /// The first try that failed.
    pub since: Timestamp,
    pub last_at: Timestamp,
    pub faults_in_a_row: u32,
    /// Before that, nothing is claimed of these lanes.
    pub rests_until: Timestamp,
}

pub trait EffectRepo {
    fn add(&self, effect: &NewEffect, at: Timestamp) -> Result<(), DbFault>;
    /// Takes so many effects of these lanes that are due, each for no longer than until
    /// `lease_until`. None while their service rests. A code that someone waits for goes first.
    fn claim_due(
        &self,
        now: Timestamp,
        lease_until: Timestamp,
        at_most: u8,
        lanes: Lanes,
    ) -> Result<Vec<ClaimedEffect>, DbFault>;
    /// Lets emails go out that found no sender ready, if they still help. To be asked now and then,
    /// because nobody says when a sender is ready. Codes that are long over are forgotten.
    fn try_mail_again(&self, now: Timestamp) -> Result<(), DbFault>;
    /// The same once an email went out. Those that are too late now were given up, and need nobody.
    fn mail_works(&self, now: Timestamp) -> Result<(), DbFault>;
    fn settle(&self, id: &Id<EffectRow>, result: &EffectResult) -> Result<(), DbFault>;
    /// Whether one with this key is being done, or was. A new one with the key would be left out.
    fn has_begun(&self, once_key: &str) -> Result<bool, DbFault>;
    fn is_done(&self, once_key: &str) -> Result<bool, DbFault>;
    /// Forgets one with this key that nobody tried yet. Whether there was one.
    fn take_back(&self, once_key: &str) -> Result<bool, DbFault>;
    /// Whether something in this lane is still to be done.
    fn is_busy(&self, lane: &str) -> Result<bool, DbFault>;
    /// What waits in this lane after a try that failed waits no longer.
    fn hurry_lane(&self, lane: &str, now: Timestamp) -> Result<(), DbFault>;
    /// What failed in these lanes, or asks what became of something, waits no longer.
    fn hurry_lanes(&self, lanes: Lanes, now: Timestamp) -> Result<(), DbFault>;
    fn trouble(&self, lanes: Lanes) -> Result<Option<TroubleRow>, DbFault>;
    /// `None`: it works again.
    fn set_trouble(&self, lanes: Lanes, trouble: Option<&TroubleRow>) -> Result<(), DbFault>;
    /// When the next one is due, and its service has rested.
    fn next_due(&self) -> Result<Option<Timestamp>, DbFault>;
    /// How many are running with a lease that is not yet over.
    fn how_many_run(&self, now: Timestamp) -> Result<u64, DbFault>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_card_set_up_reads_without_the_new_flag() {
        let old = r#"{"kind":"SetUpCardAccount","about":{"connection":"con_00000000010000000000000000","address":"https://old.example.com/hooks/con_00000000010000000000000000"}}"#;
        let effect: Effect = serde_json::from_str(old).unwrap();
        let Effect::SetUpCardAccount {
            also_with_secret, ..
        } = effect
        else {
            unreachable!("the old json is a card set-up");
        };
        assert!(!also_with_secret);
        let effect = Effect::SetUpCardAccount {
            connection: "con_00000000010000000000000000".parse().unwrap(),
            address: "https://new.example.com/hooks/con_00000000010000000000000000".to_owned(),
            also_with_secret: true,
        };
        let json = serde_json::to_string(&effect).unwrap();
        let again: Effect = serde_json::from_str(&json).unwrap();
        let Effect::SetUpCardAccount {
            also_with_secret, ..
        } = again
        else {
            unreachable!("it is a card set-up");
        };
        assert!(also_with_secret);
    }
}
