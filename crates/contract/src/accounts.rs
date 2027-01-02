//! Accounts: how people sign in, what staff can do about it, and the addresses that people keep
//! themselves.

use jiff::Timestamp;
use openmind_core::contact::Email;
use openmind_core::id::{Challenge, ContactPoint, Id, Person};
use openmind_core::locale::Locale;
use openmind_core::looks::EmailedCode;
use openmind_core::outside::Provider;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::me::Sessions;
use crate::people::Contact;
use crate::sign_in::SecondWay;
use crate::typed::{Line, Typed, Within, or_blank};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountsShown {
    /// Whoever came last stands first.
    #[default]
    Recent,
    /// Whom staff keep out.
    Blocked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListAccounts {
    #[serde(default)]
    pub show: AccountsShown,
    /// 50 if it is not said.
    pub limit: Option<Within<u32, 1, 200>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AccountLine {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    pub email: Option<String>,
    pub works_here: bool,
    /// `None`: never yet.
    #[schemars(with = "Option<String>")]
    pub last_seen_at: Option<Timestamp>,
    /// Signed in now, here or on a website of the studio.
    pub signed_in: bool,
    pub blocked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Accounts {
    pub items: Vec<AccountLine>,
    /// People with an address that is proven to be theirs.
    pub accounts: u32,
    pub signed_in: u32,
    pub blocked: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetAccount {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AccountBlock {
    pub reason: String,
    /// The colleague who decided it.
    pub by: String,
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// How one person signs in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Account {
    pub person_id: Id<Person>,
    /// The addresses that are proven to be theirs. A code goes to any of them.
    pub emails: Vec<String>,
    pub has_password: bool,
    /// What they would have to show as well.
    pub second_ways: Vec<SecondWay>,
    /// Other services that open this account.
    pub services: Vec<Provider>,
    pub sessions: Sessions,
    #[schemars(with = "Option<String>")]
    pub last_seen_at: Option<Timestamp>,
    pub blocked: Option<AccountBlock>,
    /// Whether the person who asks may change something here. For someone who works here, that is
    /// only for who gives them their role, and nobody else is told the rest: it is all empty then.
    pub may_change: bool,
}

/// Ends every sign-in of someone, here and on the studio's websites. They can sign in again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SignOutPerson {
    pub person_id: Id<Person>,
}

/// Keeps someone out until a colleague lets them in again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BlockSignIn {
    pub person_id: Id<Person>,
    /// For colleagues. The person is not told it.
    pub reason: Line<1, 300>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AllowSignIn {
    pub person_id: Id<Person>,
}

/// For someone who lost their phone and their recovery codes. Be sure that it is them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetSecondFactor {
    pub person_id: Id<Person>,
    /// Needed for someone who works here, and only then: the email with which they sign in, as they
    /// told it. The account may list one that is not theirs. It is added if they do not have it yet,
    /// and every other way into their account ends.
    #[serde(default, deserialize_with = "or_blank")]
    pub email: Option<Typed<Email>>,
}

/// Signs the person who asks out everywhere but here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SignOutElsewhere {}

/// The email addresses of the person who asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyEmails {
    pub items: Vec<Contact>,
    /// Other services that sign them in too, whatever address stands there.
    pub services: Vec<Provider>,
}

/// That service no longer signs the person in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveMyService {
    pub provider: Provider,
}

/// Sends a code to an address that the person wants to add.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartMyEmail {
    pub email: Typed<Email>,
    /// Of the email with the code. Without one, that of the company.
    #[serde(default, deserialize_with = "or_blank")]
    pub language: Option<Typed<Locale>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishMyEmail {
    pub challenge_id: Id<Challenge>,
    pub code: Typed<EmailedCode>,
}

/// What the studio sends goes there from now on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MakeMyMainEmail {
    pub contact_point_id: Id<ContactPoint>,
}

/// It no longer signs the person in. The last one that does stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveMyEmail {
    pub contact_point_id: Id<ContactPoint>,
}
