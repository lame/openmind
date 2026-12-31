//! The system that a studio leaves, read directly. There is no way here to change anything in it.
//! Each system is one adapter, and nothing after it knows which one it was.

use async_trait::async_trait;
use jiff::civil::Date;
use openmind_core::import::columns::Field;
use openmind_core::import::fetch::{BookedClass, Told, Want};
use openmind_core::import::notice::Notice;
use openmind_core::import::{ImportPart, ImportSource};
use openmind_core::secret::Secret;

use crate::service::ServiceFault;

/// What opens a studio's data there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldAccount {
    /// Ours, from the other company.
    pub app_key: Secret,
    /// The studio's number there.
    pub site: String,
    pub user: String,
    pub password: Secret,
}

/// A door that was opened.
#[derive(Clone, Copy, Debug)]
pub struct OldDoor<'a> {
    pub app_key: &'a Secret,
    pub site: &'a str,
    pub access: &'a Secret,
}

/// One thing that it says.
#[derive(Clone, PartialEq, Eq)]
pub struct ToldRow {
    pub part: ImportPart,
    pub told: Told,
}

/// It is about people, so no value is printed.
impl std::fmt::Debug for ToldRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} {:?}", self.part, self.told.keys())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub rows: Vec<ToldRow>,
    /// Where the next page begins.
    pub next: Option<u32>,
    /// The classes of this page whose bookings are worth reading.
    pub booked: Vec<BookedClass>,
}

/// What the old system told by itself, once its signature was right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OldNews {
    /// Nothing that we want to know.
    Other,
    Notice(ToldNotice),
    /// Of a kind that we want to know, in a shape that we do not. Only the names of its fields,
    /// never a value.
    Unknown {
        message: String,
        site: String,
        fields: Vec<String>,
    },
}

/// One notice that we want to know, with the numbers of where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToldNotice {
    /// Its own number, so one that comes twice counts once.
    pub message: String,
    pub site: String,
    pub notice: Notice,
}

/// The signature was not right, so nothing in the body was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotGenuine;

#[async_trait(?Send)]
pub trait OldSystem {
    /// What it can say of each thing. What is not here, it does not say, so what a file said counts.
    fn tells(&self, part: ImportPart) -> &'static [Field];
    /// Opens the door for some time.
    async fn sign_in(&self, account: &OldAccount) -> Result<Secret, ServiceFault>;
    async fn ask(&self, door: OldDoor<'_>, want: &Want, today: Date) -> Result<Page, ServiceFault>;
    /// The header that it signs with.
    fn signature_header(&self) -> &'static str;
    /// Checks the signature over the body as it came before anything in it is read.
    fn read_news(&self, key: &Secret, signature: &str, body: &[u8]) -> Result<OldNews, NotGenuine>;
}

pub trait OldSystems {
    /// `None` for one that is brought with files only.
    fn of(&self, source: ImportSource) -> Option<&dyn OldSystem>;
}
