//! All apps that a studio can connect, in one place.

use openmind_core::linked::AppProvider;
use openmind_ports::linked::{AppSignIn, Calendar, OutsideApps};

use crate::client::Outside;
use crate::google::{GoogleCalendar, GoogleSignIn};

/// Each has a client of its own, so what one is told to do never touches another.
#[derive(Clone, Debug)]
pub struct AllApps {
    google: GoogleSignIn,
    google_calendar: GoogleCalendar,
}

impl AllApps {
    pub fn new(outside: &Outside) -> Self {
        Self {
            google: GoogleSignIn::new(outside.clone()),
            google_calendar: GoogleCalendar::new(outside.clone()),
        }
    }
}

impl OutsideApps for AllApps {
    fn sign_in(&self, provider: AppProvider) -> &dyn AppSignIn {
        match provider {
            AppProvider::Google => &self.google,
        }
    }

    fn google_calendar(&self) -> &dyn Calendar {
        &self.google_calendar
    }
}
