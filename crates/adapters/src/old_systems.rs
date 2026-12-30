//! All systems that a studio can be brought over from without files, in one place.

use openmind_core::import::ImportSource;
use openmind_ports::old_system::{OldSystem, OldSystems};

use crate::client::Outside;
use crate::mindbody::Mindbody;

#[derive(Clone, Debug)]
pub struct AllOldSystems {
    mindbody: Mindbody,
}

impl AllOldSystems {
    pub fn new(outside: &Outside) -> Self {
        Self {
            mindbody: Mindbody::new(outside.clone()),
        }
    }
}

impl OldSystems for AllOldSystems {
    fn of(&self, source: ImportSource) -> Option<&dyn OldSystem> {
        match source {
            ImportSource::Mindbody => Some(&self.mindbody),
            ImportSource::Arketa | ImportSource::Csv | ImportSource::Openmind => None,
        }
    }
}
