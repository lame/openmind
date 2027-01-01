//! What the old system tells by itself of bookings and cancels. It is only a hint to ask, and
//! nothing here changes the studio.

use openmind_core::id::{Connection, Id, Import};
use openmind_core::import::fetch::SOON;
use openmind_core::import::notice::Notice;
use openmind_core::import::plan::ImportState;
use openmind_core::keys::RootKey;
use openmind_core::linked::LinkState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::old_system::{NotGenuine, OldNews, OldSystem, OldSystems};
use openmind_ports::repos::connections::OldAccountRow;
use openmind_ports::repos::imports::ImportRow;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Repos, Store};

use super::direct;
use super::erased;
use crate::action::Ask;
use crate::checkout::news::News;

/// Where the notices of all old accounts come in, each at its own address below it.
pub const OLD: &str = "old/";

/// Finds a header of a notice by the name that it signs with.
pub type Header<'a> = &'a dyn Fn(&str) -> Option<String>;

struct Here<'a> {
    row: OldAccountRow,
    kept: direct::Kept,
    system: &'a dyn OldSystem,
    import: Option<ImportRow>,
}

fn here_at<'a>(
    repos: &dyn Repos,
    systems: &'a dyn OldSystems,
    id: &Id<Connection>,
    root: &RootKey,
) -> Result<Option<Here<'a>>, DbFault> {
    let row = repos.connections().old_account_by(id)?;
    let Some(row) = row.filter(|row| row.state != LinkState::Removed) else {
        return Ok(None);
    };
    let Some(kept) = direct::unseal(&row, root) else {
        return Ok(None);
    };
    let Some(system) = systems.of(row.source) else {
        return Ok(None);
    };
    let is_open = |import: &ImportRow| {
        import.merchant == row.merchant
            && matches!(import.state, ImportState::Open | ImportState::Applied)
    };
    let import = repos.imports().all()?.into_iter().find(is_open);
    Ok(Some(Here {
        row,
        kept,
        system,
        import,
    }))
}

/// Whether an account of an old system with this id exists and was not removed.
pub fn is_there(store: &dyn Store, name: &str) -> Result<bool, DbFault> {
    let Ok(id) = name.parse::<Id<Connection>>() else {
        return Ok(false);
    };
    let mut there = false;
    store.look(&mut |repos| {
        let row = repos.connections().old_account_by(&id)?;
        there = row.is_some_and(|row| row.state != LinkState::Removed);
        Ok(())
    })?;
    Ok(there)
}

/// Hears one signed notice of the account at `name`.
pub fn hear(
    store: &dyn Store,
    systems: &dyn OldSystems,
    ask: &Ask<'_>,
    name: &str,
    (header, body): (Header<'_>, &[u8]),
) -> Result<News, DbFault> {
    let Ok(id) = name.parse::<Id<Connection>>() else {
        return Ok(News::NobodyHere);
    };
    let mut here = None;
    store.look(&mut |repos| {
        here = here_at(repos, systems, &id, &ask.secrets.root)?;
        Ok(())
    })?;
    let Some(here) = here else {
        return Ok(News::NobodyHere);
    };
    let Some(hears) = here.kept.notices.as_ref() else {
        return Ok(News::NobodyHere);
    };
    let signature = header(here.system.signature_header()).unwrap_or_default();
    let news = match here.system.read_news(&hears.key.0, &signature, body) {
        Ok(news) => news,
        Err(NotGenuine) => return Ok(News::NotGenuine),
    };
    let Some(import) = here.import.as_ref() else {
        return Ok(News::Taken);
    };
    match news {
        OldNews::Notice(told) if told.site == here.row.site => {
            keep_notice(store, ask, (import, (&told.message, &told.notice)))
        }
        OldNews::Unknown {
            message,
            site,
            fields,
        } if site == here.row.site => keep_unknown(store, ask, (&import.id, (&message, &fields))),
        OldNews::Other | OldNews::Notice(_) | OldNews::Unknown { .. } => Ok(News::Taken),
    }
}

fn keep_notice(
    store: &dyn Store,
    ask: &Ask<'_>,
    (import, told): (&ImportRow, (&str, &Notice)),
) -> Result<News, DbFault> {
    store.change(&mut |repos| {
        let is_erased =
            erased::is_notice_erased(told.1.person.as_deref(), import, repos, &ask.secrets.root)?;
        if is_erased {
            return Ok(Ending::Keep);
        }
        let kept = repos.old_notices().keep(&import.id, told, ask.now)?;
        if kept {
            let notice = told.1;
            repos.old_answers().forget_noticed(
                &import.id,
                notice.class.as_deref(),
                notice.person.as_deref(),
                notice.at,
            )?;
            let at = after(ask.now, SOON);
            repos.jobs().wake(JobName::BringOver, at)?;
        }
        Ok(Ending::Keep)
    })?;
    Ok(News::Taken)
}

fn keep_unknown(
    store: &dyn Store,
    ask: &Ask<'_>,
    (import, told): (&Id<Import>, (&str, &[String])),
) -> Result<News, DbFault> {
    store.change(&mut |repos| {
        repos.old_notices().keep_unknown(import, told, ask.now)?;
        Ok(Ending::Keep)
    })?;
    Ok(News::Taken)
}
