//! What happened with a client, as staff read it: one list of what was changed, booked, bought and
//! sent.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKind {
    Joined,
    DetailsChanged,
    ContactsChanged,
    FamilyChanged,
    /// What they said about news and offers.
    ConsentChanged,
    TagsChanged,
    LevelsChanged,
    FormSigned,
    /// The paper of a signed form was scanned.
    FormScanned,
    FormScanRemoved,
    /// Staff took back that a form was signed on paper.
    FormNotSigned,
    Archived,
    Restored,
    Erased,
    /// Another record of the same person was joined with this one.
    RecordsJoined,
    Booked,
    Waitlisted,
    PlaceOffered,
    Cancelled,
    CancelledLate,
    Came,
    DidNotCome,
    CourseJoined,
    CourseLeft,
    PassGiven,
    PassChanged,
    PassEnded,
    MembershipJoined,
    MembershipChanged,
    MembershipEnded,
    Bought,
    MoneyBack,
    /// Staff said that they made good what their bank took back.
    DisputeSettled,
    CreditChanged,
    SentBookingNews,
    SentReminder,
    SentRequestNews,
    SentReceipt,
    SentBill,
    SentCardNews,
    SentSecurityNews,
    /// News or an offer to a group of clients.
    SentCampaign,
}
