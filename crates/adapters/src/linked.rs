//! All apps that a studio can connect, in one place.

use openmind_core::linked::AppProvider;
use openmind_ports::linked::{
    AppKeys, AppSignIn, Audience, Calendar, Folder, OutsideApps, OwnTimes,
};

use crate::client::Outside;
use crate::google::{GoogleCalendar, GoogleDrive, GoogleSignIn};
use crate::mailchimp::Mailchimp;

/// Each has a client of its own, so what one is told to do never touches another.
#[derive(Clone, Debug)]
pub struct AllApps {
    google: GoogleSignIn,
    google_calendar: GoogleCalendar,
    google_drive: GoogleDrive,
    mailchimp: Mailchimp,
}

impl AllApps {
    pub fn new(outside: &Outside) -> Self {
        Self {
            google: GoogleSignIn::new(outside.clone()),
            google_calendar: GoogleCalendar::new(outside.clone()),
            google_drive: GoogleDrive::new(outside.clone()),
            mailchimp: Mailchimp::new(outside.clone()),
        }
    }
}

impl OutsideApps for AllApps {
    fn sign_in(&self, provider: AppProvider) -> &dyn AppSignIn {
        match provider {
            AppProvider::Google => &self.google,
            AppProvider::Mailchimp => &self.mailchimp,
        }
    }

    fn keys(&self, provider: AppProvider) -> Option<&dyn AppKeys> {
        match provider {
            AppProvider::Google => None,
            AppProvider::Mailchimp => Some(&self.mailchimp),
        }
    }

    fn google_calendar(&self) -> &dyn Calendar {
        &self.google_calendar
    }

    fn google_drive(&self) -> &dyn Folder {
        &self.google_drive
    }

    fn own_calendar(&self) -> &dyn Calendar {
        &self.google_calendar
    }

    fn own_times(&self) -> &dyn OwnTimes {
        &self.google_calendar
    }

    fn mailchimp(&self) -> &dyn Audience {
        &self.mailchimp
    }
}
