//! What someone has on their own home page.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::slug::Slug;

use crate::database::DbFault;

pub trait FavoriteRepo {
    /// `None` until they chose.
    fn favorites(&self, person: &Id<Person>) -> Result<Option<Vec<String>>, DbFault>;
    fn set_favorites(
        &self,
        person: &Id<Person>,
        keys: &[Slug],
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// As if they had never chosen.
    fn forget_favorites(&self, person: &Id<Person>) -> Result<(), DbFault>;
}
