//! The system that a studio leaves, read directly. There is no way here to change anything in it.
//! Each system is one adapter, and nothing after it knows which one it was.

use async_trait::async_trait;
use jiff::civil::Date;
use openmind_core::import::columns::Field;
use openmind_core::import::fetch::{BookedClass, Told, Want};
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

#[async_trait(?Send)]
pub trait OldSystem {
    /// What it can say of each thing. What is not here, it does not say, so what a file said counts.
    fn tells(&self, part: ImportPart) -> &'static [Field];
    /// Opens the door for some time.
    async fn sign_in(&self, account: &OldAccount) -> Result<Secret, ServiceFault>;
    async fn ask(&self, door: OldDoor<'_>, want: &Want, today: Date) -> Result<Page, ServiceFault>;
}

pub trait OldSystems {
    /// `None` for one that is brought with files only.
    fn of(&self, source: ImportSource) -> Option<&dyn OldSystem>;
}
