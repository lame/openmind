//! The first set-up, and signing in.

use openmind_core::id::{Challenge, Id, Person};
use openmind_core::secret::Secret;
use openmind_core::sign_in::Client;
use openmind_core::studio::StudioStyle;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Everything a new instance needs to know. All of it can be changed later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetUp {
    /// The code the installer showed.
    pub code: String,
    pub owner: Owner,
    #[schemars(length(min = 1, max = 80))]
    pub company_name: String,
    /// The first studio. Without a name it is called as the company is.
    pub studio_name: Option<String>,
    pub studio_style: StudioStyle,
    /// Such as `en` or `es-US`.
    pub language: String,
    /// By its IANA name, such as `America/New_York`.
    pub time_zone: String,
    /// Three letters, such as `USD`.
    pub currency: String,
}

/// The person who may do everything. More owners can be added later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Owner {
    #[schemars(length(min = 1, max = 80))]
    pub given_name: String,
    #[schemars(length(max = 80))]
    pub family_name: String,
    pub email: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartEmailSignIn {
    pub email: String,
    /// For the email, such as `es`. Without it, the company's language is used.
    pub language: Option<String>,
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
    pub code: String,
    pub client: Client,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordSignIn {
    pub email: String,
    pub password: Token,
    pub client: Client,
}

/// Replaces the password, or sets the first one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPassword {
    /// Between 10 and 128 letters. No rules about signs, but not only digits.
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SecondWay {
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
    /// The six digits the app shows now.
    Authenticator { code: String },
    /// One of the ten codes that were shown once.
    RecoveryCode { code: String },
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
    pub code: String,
}

/// For the day the phone is lost. They are shown once, and each works once.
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
