//! The one shape of every failure. It holds no sentences: the app writes them in the reader's
//! language.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Problem {
    pub code: ProblemCode,
    /// The HTTP status of this answer.
    pub status: u16,
    /// Facts for the sentence, such as numbers, days and ids.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, Param>,
    /// For a form: which fields are wrong, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldProblem>,
    /// Names this failure in the logs.
    pub reference: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Param {
    Number(i64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FieldProblem {
    pub field: String,
    pub code: FieldCode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FieldCode {
    Missing,
    TooShort,
    TooLong,
    WrongForm,
    /// Among the first anyone would guess.
    WellKnown,
    /// Another one has the same name.
    Taken,
    /// A web address where pages of many people stand, so anyone could speak for the studio.
    SharedAddress,
}

/// New codes may be added. An app that does not know one shows a general sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProblemCode {
    UnreadableRequest,
    TooLarge,
    WrongFields,
    NeedsIdempotencyKey,
    /// The key was used before, for another request.
    KeyUsedBefore,
    NeedsSignIn,
    /// Sign in again first, because the last time is too long ago.
    NeedsFreshSignIn,
    /// A second factor is needed, or the last time is too long ago.
    NeedsStrongSignIn,
    /// They work here, and this sign-in showed only one factor. With a second one it goes on.
    NeedsSecondFactor,
    NotAllowed,
    /// The studio keeps this person out. Only the studio can let them in again.
    SignInBlocked,
    /// An agent asked for something only a person may do.
    NeedsPerson,
    /// A website of the studio asked for something that is done on our own pages. `url` says where.
    OnOurPagesOnly,
    /// The page has another address than the ones that the studio wrote down. For its builder.
    OriginNotListed,
    /// The key of a website's server ended, was never ours, or is for another address than the one in
    /// `Origin`. For its builder.
    SiteKeyOver,
    /// The studio does not let visitors do this on that website. For its builder.
    TurnedOffHere,
    /// A try-out studio has its own made-up service for this, and no other.
    NotInTryOut,
    NotFound,
    ChangedMeanwhile,
    /// The code is not the right one. It can be tried again.
    WrongCode,
    /// The code was used, is too old, or was tried too often. Ask for a new one.
    CodeOver,
    TooManyRequests,
    /// The address or the password is wrong. It does not say which.
    WrongPassword,
    /// The command ran before, and its answer was shown only then.
    ShownOnce,
    /// Another service said who they are, but is not sure enough to open what this address has
    /// here. A code by email is.
    UseEmailCode,
    /// It has to be removed first.
    AlreadyThere,
    /// Nobody needs more email addresses than they have now. One can go first.
    TooManyAddresses,
    /// It signs in someone else here. That may be a second record of the same person, and the studio
    /// can join the two.
    AddressTaken,
    /// A program does not say who it is, or would send the person to an address it did not name.
    UnknownProgram,
    /// The company would have no owner left.
    LastOwner,
    /// Whoever works here keeps at least one second factor. Another one can be added first.
    LastSecondFactor,
    /// What was asked for does not fit the state it is in now, such as a post that is already out.
    WrongMoment,
    /// What is bought does not pay for the place that is kept, or that place is not the caller's.
    DoesNotFit,
    /// Many cards were declined, so the box has to show that a person is there first.
    NeedsRobotCheck,
    /// The network would refuse the post. Its `problems` say why.
    PostNotReady,
    /// The network takes no more posts in 24 hours.
    DailyLimit,
    /// Someone still has it, or something is still planned with it.
    InUse,
    /// Something stands in the way of joining two records. Comparing them says what.
    CannotJoin,
    /// Something has to be settled first, such as a membership or an order.
    NotSettled,
    /// Something else is in the room then. `day` says when.
    RoomTaken,
    /// The instructor does something else then. `day` says when.
    InstructorTaken,
    /// The clocks change on `day`, and this time is skipped or comes twice.
    ClockChange,
    /// Someone else took that time, or it is not free. `closest` has up to three that are, with a
    /// space between them.
    TimeTaken,
    /// Someone else has said yes to this class already.
    SomeoneSaidYes,
    /// This time can only be asked for.
    AskFirst,
    /// It is cancelled or over.
    NotOpen,
    /// Booking has not opened yet. `opens_at` says when it does.
    NotOpenYet,
    /// It is too late to book or to cancel this.
    BookingClosed,
    /// Every place is taken. `can_wait` is 1 when there is a line to wait in, and 0 when not.
    SessionFull,
    /// The person has no pass for this.
    NoUsablePass,
    /// The pass must be unfrozen first.
    PassFrozen,
    /// The pass is on hold until its payment is settled.
    PassStopped,
    /// People join this course as a whole, and not one session of it.
    CourseOnly,
    /// They are in this course.
    AlreadyJoined,
    /// The person has something else at that time.
    BookedElsewhere,
    /// The studio does not take bookings with Openmind yet, or has paused them.
    NotLive,
    /// Changes to this flag need a second person: one plans it, another approves.
    NeedsSecondPerson,
    /// The studio takes no cards here at the moment.
    NoCards,
    /// The card reader still asks for another card.
    ReaderAtWork,
    /// No email service that takes marketing is connected here.
    NoMarketingEmail,
    /// A marketing email has to name the studio's postal address, and it has none yet.
    NoPostalAddress,
    /// They said no themselves, so only they can say yes again.
    TheirOwnNo,
    /// There is no such discount code, or it does not work yet.
    UnknownDiscount,
    /// The discount code no longer works.
    DiscountOver,
    /// The buyer has used the discount code as often as they may.
    DiscountUsed,
    /// The code of a client works only for someone new, whom they bring.
    OnlyNewClients,
    /// The code of a client takes nothing off this sale, so it is better kept for another.
    CodeGivesNothing,
    /// Without anyone at the desk, the code does not work for what was picked.
    DiscountNotForThis,
    /// There is no such gift card.
    UnknownGiftCard,
    /// The gift card was used or paid back, or nobody used it in time.
    GiftCardOver,
    /// The studios have different currencies, so their amounts have no sum. Ask about one of them.
    TwoCurrencies,
    /// A colleague who may has to look at it first.
    NeedsReview,
    /// The set-up was done before, so it is closed for good.
    AlreadySetUp,
    /// The company has not finished its set-up.
    NotSetUp,
    Unavailable,
    /// Another service that this needs did not answer as it should.
    ServiceUnavailable,
    /// The person said yes, but took out the rights that the app needs.
    RightsNotGiven,
    /// No app is registered with that provider for this instance.
    AppNotRegistered,
    /// The account at Cloudflare that this needs is not set up here.
    NotSetUpHere,
    /// The video is longer than what still fits. `minutes` says how many do.
    NoRoomForVideo,
    /// The studio's pages can only be read for now.
    StudioReadOnly,
    /// This studio is closed for now.
    StudioClosed,
    /// The studio is moving between hosts and stands still for a short while. Try again later.
    Moving,
    /// The studio has moved to another address, in `address`.
    Moved,
    /// This browser made a connection that a quantum computer could open later, so it has to be
    /// updated. The studio's own pages say how.
    OldConnection,
}

impl ProblemCode {
    /// Whether the installation does what it should when it answers this, although its status says
    /// that it can't do anything now.
    pub fn is_expected(self) -> bool {
        matches!(
            self,
            Self::NotSetUp | Self::Moving | Self::StudioReadOnly | Self::StudioClosed
        )
    }

    #[expect(clippy::too_many_lines, reason = "a list with one line for each code")]
    pub fn status(self) -> u16 {
        match self {
            Self::UnreadableRequest | Self::NeedsIdempotencyKey => 400,
            Self::NeedsSignIn => 401,
            Self::NeedsFreshSignIn
            | Self::NeedsStrongSignIn
            | Self::NeedsSecondFactor
            | Self::NotAllowed
            | Self::SignInBlocked
            | Self::NeedsReview
            | Self::NeedsPerson
            | Self::OnOurPagesOnly
            | Self::OriginNotListed
            | Self::SiteKeyOver
            | Self::TurnedOffHere
            | Self::NotInTryOut
            | Self::OldConnection => 403,
            Self::NotFound => 404,
            Self::TooLarge => 413,
            Self::KeyUsedBefore
            | Self::ChangedMeanwhile
            | Self::TimeTaken
            | Self::SomeoneSaidYes
            | Self::AskFirst
            | Self::AlreadySetUp
            | Self::ShownOnce
            | Self::UseEmailCode
            | Self::LastOwner
            | Self::LastSecondFactor
            | Self::WrongMoment
            | Self::NeedsRobotCheck
            | Self::InUse
            | Self::CannotJoin
            | Self::NotSettled
            | Self::RoomTaken
            | Self::InstructorTaken
            | Self::NotOpen
            | Self::NotOpenYet
            | Self::BookingClosed
            | Self::SessionFull
            | Self::NoUsablePass
            | Self::PassFrozen
            | Self::PassStopped
            | Self::BookedElsewhere
            | Self::CourseOnly
            | Self::AlreadyJoined
            | Self::NotLive
            | Self::NeedsSecondPerson
            | Self::NoCards
            | Self::ReaderAtWork
            | Self::NoMarketingEmail
            | Self::NoPostalAddress
            | Self::TheirOwnNo
            | Self::DiscountOver
            | Self::DiscountUsed
            | Self::OnlyNewClients
            | Self::CodeGivesNothing
            | Self::DiscountNotForThis
            | Self::GiftCardOver
            | Self::RightsNotGiven
            | Self::AppNotRegistered
            | Self::NotSetUpHere
            | Self::NoRoomForVideo
            | Self::TwoCurrencies
            | Self::AlreadyThere
            | Self::TooManyAddresses
            | Self::AddressTaken => 409,
            Self::WrongFields
            | Self::DoesNotFit
            | Self::UnknownGiftCard
            | Self::PostNotReady
            | Self::DailyLimit
            | Self::ClockChange
            | Self::WrongCode
            | Self::WrongPassword
            | Self::UnknownProgram
            | Self::UnknownDiscount
            | Self::CodeOver => 422,
            Self::TooManyRequests => 429,
            Self::NotSetUp
            | Self::Unavailable
            | Self::ServiceUnavailable
            | Self::StudioReadOnly
            | Self::StudioClosed
            | Self::Moving => 503,
            Self::Moved => 410,
        }
    }
}
