//! Pictures in emails to clients. The same picture has the same address in every email, so nobody
//! can tell who opened one.

use std::collections::BTreeSet;

use openmind_contract::problem::ProblemCode;
use openmind_core::id::{Id, MediaItem};
use openmind_core::keys::RootKey;
use openmind_core::mail_page::{MailPicture, picture_token, read_picture_token};
use openmind_core::media::{MediaKind, fits_email};
use openmind_core::social::PeopleShown;
use openmind_ports::database::DbFault;
use openmind_ports::repos::marketing::Kept;
use openmind_ports::repos::media::{FileRow, MediaRow};
use openmind_ports::repos::{Repos, Store};

use crate::action::{Ask, Refusal, Stop};
use crate::actions::Failed;
use crate::form::Form;
use crate::run::failed;

/// Where whoever reads an email loads its pictures. The token follows.
pub const ADDRESS: &str = "/api/v1/public/emails/picture/";
/// How many pictures one email may show.
pub const MOST: usize = 5;

/// Whether an email can show a picture as it is.
pub(super) fn fits_an_email(row: &MediaRow) -> bool {
    let is_picture = matches!(row.file.kind, MediaKind::Picture(_));
    is_picture && (row.has_small || fits_email(row.file.kind, row.file.bytes))
}

/// Whether an email may show this picture now.
fn may_show(row: &MediaRow) -> bool {
    row.kept == Kept::Yes && row.people != PeopleShown::NotAskedYet && fits_an_email(row)
}

/// Whether the pictures of an email that is written or changed may go with it.
pub(super) fn check(form: &mut Form, ids: &[Id<MediaItem>], repos: &dyn Repos) -> Result<(), Stop> {
    let mut seen = BTreeSet::new();
    let mut fits = ids.len() <= MOST;
    for id in ids {
        let is_new = seen.insert(id);
        let is_there = repos
            .media()
            .get(id)?
            .is_some_and(|row| row.kept == Kept::Yes && fits_an_email(&row));
        fits = fits && is_new && is_there;
    }
    form.check("pictures", fits);
    Ok(())
}

/// Whether every picture of an email is described and its people were asked.
pub(super) fn check_ready(ids: &[Id<MediaItem>], repos: &dyn Repos) -> Result<(), Stop> {
    for id in ids {
        let is_ready = repos.media().get(id)?.is_some_and(|row| {
            row.kept == Kept::Yes
                && !row.alt_text.is_empty()
                && row.people != PeopleShown::NotAskedYet
        });
        if !is_ready {
            return Err(Refusal::wrong("pictures").into());
        }
    }
    Ok(())
}

/// Those of the pictures that may be shown now, in their order.
pub(super) fn shown(
    ids: &[Id<MediaItem>],
    repos: &dyn Repos,
    (origin, root): (&str, &RootKey),
) -> Result<Vec<MailPicture>, DbFault> {
    let mut pictures = Vec::new();
    for id in ids {
        let row = repos.media().get(id)?;
        let Some(row) = row.filter(may_show) else {
            continue;
        };
        let token = picture_token(root, id);
        pictures.push(MailPicture {
            address: format!("{origin}{ADDRESS}{token}"),
            alt: row.alt_text,
            width: row.width,
        });
    }
    Ok(pictures)
}

/// The file of a picture in an email, for whoever opens it, who is not signed in.
pub fn find(store: &dyn Store, ask: &Ask<'_>, token: &str) -> Result<FileRow, Failed> {
    let found = || {
        let id = read_picture_token(&ask.secrets.root, token).ok_or(ProblemCode::NotFound)?;
        let mut found = Err(DbFault::Unavailable.into());
        store.look(&mut |repos| {
            found = shown_file(&id, repos);
            Ok(())
        })?;
        found
    };
    found().map_err(|stop: Stop| failed(stop, ask))
}

fn shown_file(id: &Id<MediaItem>, repos: &dyn Repos) -> Result<FileRow, Stop> {
    let row = repos.media().get(id)?.ok_or(ProblemCode::NotFound)?;
    if !may_show(&row) {
        return Err(ProblemCode::NotFound.into());
    }
    Ok(repos.media().small(id)?.unwrap_or(row.file))
}
