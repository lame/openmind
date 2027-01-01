//! For work that waits for something outside in between, and that a second one of its kind would
//! disturb.

use std::cell::Cell;

/// Lets one in at a time.
#[derive(Debug, Default)]
pub struct OneAtATime(Cell<bool>);

/// Whoever is in. The next one may enter when this is gone.
#[derive(Debug)]
pub struct Inside<'a>(&'a Cell<bool>);

impl OneAtATime {
    /// `None` while another one is in.
    pub fn enter(&self) -> Option<Inside<'_>> {
        (!self.0.replace(true)).then(|| Inside(&self.0))
    }
}

impl Drop for Inside<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}
