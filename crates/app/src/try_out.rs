//! A try-out studio: the same release, with everything outside made up. An agent can build a website
//! on it, book and pay, and nobody hears of it. Docs: section 19, "The try-out studio".

pub mod fill;

use std::fmt;

use jiff::Timestamp;
use openmind_contract::sites::SiteAllows;
use openmind_contract::try_out::{TryOutMailInfo, TryOutMails};
use openmind_core::id::{Id, Payment, Site};
use openmind_core::site::Origin;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::DbFault;
use openmind_ports::repos::sites::SiteRow;
use openmind_ports::repos::try_out::TryOutMail;
use openmind_ports::repos::{Ending, Store};

use crate::action::Ask;
use crate::checkout::follow::look_at;

/// Only a try-out studio has what is in here.
pub const FOLDER: &str = "/api/try-out/";
/// Where its mail can be read.
pub const MAIL: &str = "/api/try-out/mail";
/// Fills an empty one with the snapshot of a real studio.
pub const FILL: &str = "/api/try-out/fill";
/// What someone answers their made-up bank.
pub const BANK: &str = "/api/try-out/bank";
/// What someone typed into the card form of one of our own pages.
pub const CARD: &str = "/api/try-out/card";
/// The word in `features` of the instance.
pub const FEATURE: &str = "try_out";
/// Nobody has an address there.
const NOBODYS: &str = "@example.com";
const MOST_MAILS: u16 = 500;
const MOST_SHOWN: u16 = 20;
const SITE: &str = "Try-out";
/// Each port is one, and an agent may use a new one each time.
const MOST_ORIGINS: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CannotStart {
    /// The settings say that this is a try-out studio and the database says it is not, or the other
    /// way round.
    OtherKind,
    Db(DbFault),
}

impl fmt::Display for CannotStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OtherKind => f.write_str(
                "the setting TRY_OUT does not fit this database: a real studio and a try-out never become each other",
            ),
            Self::Db(fault) => fault.fmt(f),
        }
    }
}

impl std::error::Error for CannotStart {}

impl From<DbFault> for CannotStart {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

/// Writes the kind into an empty database, and compares it from then on.
pub fn settle(store: &dyn Store, is_wanted: bool, now: Timestamp) -> Result<(), CannotStart> {
    let mut fits = false;
    store.change(&mut |repos| {
        let begins = is_wanted && !repos.try_out().is_one()? && repos.company().get()?.is_none();
        if begins {
            repos.try_out().begin(now)?;
        }
        fits = repos.try_out().is_one()? == is_wanted;
        Ok(Ending::Keep)
    })?;
    fits.then_some(()).ok_or(CannotStart::OtherKind)
}

/// Lists the address of a page on somebody's own computer when it first asks.
pub fn let_in(
    store: &dyn Store,
    origin: &str,
    ids: &dyn IdSource,
    now: Timestamp,
) -> Result<(), DbFault> {
    let Some(origin) = Origin::on_own_computer(origin) else {
        return Ok(());
    };
    store.change(&mut |repos| {
        let sites = repos.sites().list()?;
        if sites.iter().any(|site| site.origins.contains(&origin)) {
            return Ok(Ending::Keep);
        }
        if let Some(mut site) = sites.into_iter().find(|site| site.name == SITE) {
            let old = site.origins.len().saturating_sub(MOST_ORIGINS);
            site.origins.drain(..old);
            site.origins.push(origin.clone());
            repos.sites().change(&site)?;
            return Ok(Ending::Keep);
        }
        let id: Id<Site> = ids
            .next("sit")
            .parse()
            .map_err(|_| DbFault::Corrupt { column: "site_id" })?;
        let site = SiteRow {
            id,
            studio: None,
            name: SITE.to_owned(),
            origins: vec![origin.clone()],
            returns: Vec::new(),
            allows: SiteAllows {
                sign_in: true,
                payment: true,
            },
            version: 1,
        };
        repos.sites().add(&site, now)?;
        Ok(Ending::Keep)
    })
}

/// What it would have sent to this address.
pub fn mails(store: &dyn Store, to: &str) -> Result<TryOutMails, DbFault> {
    let mut found = Vec::new();
    store.look(&mut |repos| {
        found = repos.try_out().mails(&to.to_lowercase(), MOST_SHOWN)?;
        Ok(())
    })?;
    let items = found.into_iter().map(|mail| TryOutMailInfo {
        to: mail.to,
        subject: mail.subject,
        text: mail.body,
        sent_at: mail.sent_at,
    });
    Ok(TryOutMails {
        items: items.collect(),
    })
}

/// Keeps what would be sent. Anyone can read it, so it takes only addresses that are nobody's, and
/// answers `false` for the others.
pub fn keep_mail(store: &dyn Store, mail: TryOutMail) -> Result<bool, DbFault> {
    let to = mail.to.to_lowercase();
    if !to.ends_with(NOBODYS) {
        return Ok(false);
    }
    let mail = TryOutMail { to, ..mail };
    store.change(&mut |repos| {
        repos.try_out().keep_mail(&mail, MOST_MAILS)?;
        Ok(Ending::Keep)
    })?;
    Ok(true)
}

/// A real provider would send news once the money is there.
pub fn has_news(
    store: &dyn Store,
    payment: &str,
    at: Timestamp,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Ok(id) = payment.parse::<Id<Payment>>() else {
        return Ok(());
    };
    store.change(&mut |repos| {
        if let Some(row) = repos.card_payments().get(&id)? {
            look_at(&row, at, repos, ask)?;
        }
        Ok(Ending::Keep)
    })
}
