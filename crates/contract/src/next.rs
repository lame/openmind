//! What a website does after a failure. It is the same for each code, so that a page needs few cases.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::problem::ProblemCode;

/// New ones may be added. A page that does not know one does what it does for `give_up`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Next {
    /// Ask for the email address, and send a code.
    SignIn,
    /// Something has changed. Read again, and show what is possible now.
    AskAgain,
    /// It can't be had in this way. Offer another: sell a pass that covers it, ask the studio for the
    /// time, or join the whole course.
    OtherWay,
    /// Wait for `params.minutes`, or for some seconds where that is missing, then send the same again
    /// with the same key. Don't do it by itself when it is more than a minute: say it, with a button.
    Wait,
    /// Say what is wrong beside the field, and let the visitor change it.
    Correct,
    /// Only our own pages do this. Link to `params.url`, or to `params.address` when the studio moved.
    GoToInstance,
    /// The page itself is wrong, or not listed. Write the code to the console.
    TellBuilder,
    /// Link to the studio's own pages.
    GiveUp,
}

impl ProblemCode {
    #[expect(clippy::too_many_lines, reason = "a list with one line for each code")]
    pub fn next(self) -> Next {
        match self {
            Self::NeedsSignIn | Self::CodeOver => Next::SignIn,
            Self::ChangedMeanwhile
            | Self::WrongMoment
            | Self::NeedsRobotCheck
            | Self::SessionFull
            | Self::TimeTaken
            | Self::NotFound
            | Self::NotOpen
            | Self::NotOpenYet
            | Self::BookingClosed
            | Self::BookedElsewhere
            | Self::AlreadyJoined
            | Self::AlreadyThere
            | Self::TooManyAddresses
            | Self::AddressTaken => Next::AskAgain,
            Self::NoUsablePass | Self::AskFirst | Self::CourseOnly => Next::OtherWay,
            Self::TooManyRequests
            | Self::Unavailable
            | Self::ServiceUnavailable
            | Self::StudioReadOnly
            | Self::StudioClosed
            | Self::Moving => Next::Wait,
            Self::WrongFields
            | Self::WrongCode
            | Self::DoesNotFit
            | Self::UnknownDiscount
            | Self::DiscountOver
            | Self::DiscountUsed
            | Self::OnlyNewClients
            | Self::CodeGivesNothing
            | Self::DiscountNotForThis
            | Self::UnknownGiftCard
            | Self::GiftCardOver => Next::Correct,
            Self::OnOurPagesOnly | Self::Moved => Next::GoToInstance,
            Self::OriginNotListed
            | Self::SiteKeyOver
            | Self::TurnedOffHere
            | Self::NotInTryOut
            | Self::NeedsIdempotencyKey
            | Self::KeyUsedBefore
            | Self::TooLarge
            | Self::UnreadableRequest => Next::TellBuilder,
            Self::NeedsFreshSignIn
            | Self::NeedsStrongSignIn
            | Self::NeedsSecondFactor
            | Self::NotAllowed
            | Self::SignInBlocked
            | Self::NeedsPerson
            | Self::WrongPassword
            | Self::ShownOnce
            | Self::UseEmailCode
            | Self::UnknownProgram
            | Self::LastOwner
            | Self::LastSecondFactor
            | Self::PostNotReady
            | Self::DailyLimit
            | Self::InUse
            | Self::RoomTaken
            | Self::InstructorTaken
            | Self::ClockChange
            | Self::PassFrozen
            | Self::PassStopped
            | Self::NotLive
            | Self::NeedsSecondPerson
            | Self::NoCards
            | Self::NoMarketingEmail
            | Self::NoPostalAddress
            | Self::TheirOwnNo
            | Self::NeedsReview
            | Self::AlreadySetUp
            | Self::NotSetUp
            | Self::SomeoneSaidYes
            | Self::ReaderAtWork
            | Self::RightsNotGiven
            | Self::AppNotRegistered
            | Self::NotSetUpHere
            | Self::NoRoomForVideo
            | Self::CannotJoin
            | Self::NotSettled
            | Self::TwoCurrencies
            | Self::OldConnection => Next::GiveUp,
        }
    }
}
