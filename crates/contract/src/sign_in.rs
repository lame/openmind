//! The first set-up, and signing in.

use jiff::Timestamp;
use openmind_core::contact::Email;
use openmind_core::id::{Challenge, Id, Person};
use openmind_core::locale::Locale;
use openmind_core::looks::{AppCode, EmailedCode, RecoveryCode};
use openmind_core::money::Currency;
use openmind_core::password::NewPassword;
use openmind_core::secret::Secret;
use openmind_core::sign_in::Client;
use openmind_core::studio::StudioStyle;
use openmind_core::zone::Zone;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed, or_blank};

/// Everything a new instance needs to know. All of it can be changed later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetUp {
    /// The code the installer showed.
    pub code: Line<1, 200>,
    pub owner: Owner,
    pub company_name: Line<1, 80>,
    /// The first studio. Without a name it is called as the company is.
    pub studio_name: Option<Line<0, 80>>,
    pub studio_style: StudioStyle,
    /// Such as `en` or `es-US`.
    pub language: Typed<Locale>,
    /// By its IANA name, such as `America/New_York`.
    pub time_zone: Typed<Zone>,
    /// Three letters, such as `USD`.
    pub currency: Typed<Currency>,
}

/// The person who may do everything. More owners can be added later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Owner {
    pub given_name: Line<1, 80>,
    pub family_name: Line<0, 80>,
    pub email: Typed<Email>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartEmailSignIn {
    pub email: Typed<Email>,
    /// For the email, such as `es`. Without it, the company's language is used.
    #[serde(default, deserialize_with = "or_blank")]
    pub language: Option<Typed<Locale>>,
}

/// The same for every address, whether somebody has it or not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CodeSent {
    /// To send back with the code.
    pub challenge_id: Id<Challenge>,
    pub minutes: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishEmailSignIn {
    pub challenge_id: Id<Challenge>,
    /// The eight digits of the email. Spaces do not matter.
    pub code: Typed<EmailedCode>,
    pub client: Client,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordSignIn {
    pub email: Typed<Email>,
    pub password: Token,
    pub client: Client,
}

/// Replaces the password, or sets the first one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPassword {
    /// Between 10 and 128 letters. No rules about signs, but not only digits.
    #[schemars(with = "NewPassword")]
    pub password: Token,
}

/// What a right first step leads to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SignInAnswer {
    SignedIn(SignedIn),
    /// The person has a second factor, and is not signed in before it was shown.
    SecondStep(SecondStep),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SecondStep {
    pub challenge_id: Id<Challenge>,
    /// Any one of these will do.
    pub ways: Vec<SecondWay>,
    /// What to ask the browser or phone for, if a passkey is one of the ways.
    pub passkey: Option<PasskeyAsk>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SecondWay {
    Passkey,
    Authenticator,
    RecoveryCode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishSecondStep {
    pub challenge_id: Id<Challenge>,
    pub proof: SecondProof,
    pub client: Client,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SecondProof {
    Passkey(PasskeyProof),
    /// The six digits the app shows now.
    Authenticator {
        code: Typed<AppCode>,
    },
    /// One of the ten codes that were shown once.
    RecoveryCode {
        code: Typed<RecoveryCode>,
    },
}

/// Asks someone who is signed in for their second factor again, before a serious step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartConfirm {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartAuthenticator {}

/// For the app. It is shown once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AuthenticatorStarted {
    /// To type into the app by hand.
    pub secret: Token,
    /// To show as a QR code.
    pub address: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmAuthenticator {
    /// The six digits the app shows now, as proof that it works.
    pub code: Typed<AppCode>,
}

/// For the day the phone is lost. They are shown once, and each works once. Empty if the person has
/// some already, from another second factor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RecoveryCodes {
    pub codes: Vec<Token>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveAuthenticator {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenewRecoveryCodes {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SignedIn {
    pub person_id: Id<Person>,
    /// Someone new, whose name is not known yet.
    pub needs_name: bool,
    /// For phones, to send as `Authorization: Bearer`. A browser gets a cookie in its place.
    pub token: Option<Token>,
    #[serde(skip)]
    pub cookie: Option<Secret>,
}

/// What to ask the browser or phone for. Texts of bytes are base64url, here and in the answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PasskeyAsk {
    pub challenge: String,
    /// The host that the passkeys belong to: the "relying party id".
    pub site: String,
    /// The passkeys that would do. Empty: any that the person picks.
    pub credential_ids: Vec<String>,
}

/// The use of a passkey, as the browser or phone gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasskeyProof {
    pub credential_id: String,
    pub client_data: String,
    pub authenticator_data: String,
    pub signature: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartPasskeySignIn {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PasskeySignInStarted {
    pub challenge_id: Id<Challenge>,
    pub passkey: PasskeyAsk,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishPasskeySignIn {
    pub challenge_id: Id<Challenge>,
    pub passkey: PasskeyProof,
    pub client: Client,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartPasskey {}

/// What the browser or phone needs to make a passkey.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PasskeyStarted {
    pub challenge_id: Id<Challenge>,
    pub challenge: String,
    /// The host that it will belong to: the "relying party id".
    pub site: String,
    pub company_name: String,
    /// The "user id" of the passkey, as text and not as base64url.
    pub person_id: Id<Person>,
    /// What tells this account from another, such as an email address.
    pub account: String,
    pub person_name: String,
    /// COSE numbers, the best first.
    pub algorithms: Vec<i32>,
    /// Passkeys the person has already, so the same device is not added twice.
    pub credential_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishPasskey {
    pub challenge_id: Id<Challenge>,
    /// What to call it, such as the name of the phone.
    pub label: Line<1, 80>,
    pub client_data: String,
    pub authenticator_data: String,
    /// What `getPublicKey()` gives. Nothing if the browser does not know this kind of key.
    pub public_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Passkeys {
    /// The host they belong to: the "relying party id".
    pub site: String,
    pub items: Vec<PasskeyInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PasskeyInfo {
    pub credential_id: String,
    pub label: String,
    #[schemars(with = "String")]
    pub created_at: Timestamp,
    #[schemars(with = "Option<String>")]
    pub last_used_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemovePasskey {
    pub credential_id: String,
}

/// A secret on its way: a password, or something shown once in the answer that made it. It is
/// never printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token(pub Secret);

impl Serialize for Token {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.0.reveal())
    }
}

impl<'de> Deserialize<'de> for Token {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from).map(|text| Self(Secret::new(text)))
    }
}

impl JsonSchema for Token {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Token".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        String::json_schema(generator)
    }
}
