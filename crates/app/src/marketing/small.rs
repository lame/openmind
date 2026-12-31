//! The small copy of a picture, for lists and websites. The browser of a person makes it, because
//! to do that here takes more time than one request has.

use openmind_contract::media::MediaInfo;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::id::{Id, MediaItem};
use openmind_core::media::{MediaKind, mark};
use openmind_core::picture::{Picture, PictureKind};
use openmind_ports::database::DbFault;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::media::FileRow;
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::Written;

use super::makes;
use super::media::{info, look_for, media, note, outcome};
use crate::action::{Ask, CalledFrom, Facts, Refusal, Stop};
use crate::actions::{Failed, Outcome};
use crate::run::allow;

/// Where its bytes come in and go out.
pub const ADDRESS: &str = "/api/v1/marketing/media/small";
/// Enough for a phone to show it sharp, and no more.
pub const LARGEST: usize = 512 * 1024;
const LONGEST_SIDE: u32 = 1_600;

pub(crate) const UPLOAD: Facts = Facts {
    name: "upload_small_picture",
    path: ADDRESS,
    title: "Add a small copy of a picture",
    description: "Takes in a small copy of a picture that is there.",
    from: CalledFrom::OwnPages,
    // Websites show it in place of the picture, so no program may choose it.
    scope: None,
};

/// Takes it in once. A second one gives the picture as it is, so to send it twice does no harm.
pub async fn upload(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    media_id: &str,
    bytes: &[u8],
) -> Outcome {
    outcome(take_in((store, files), ask, media_id, bytes).await, ask)
}

async fn take_in(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    media_id: &str,
    bytes: &[u8],
) -> Result<MediaInfo, Stop> {
    allow(ask, &UPLOAD, &makes())?;
    let media_id = media_id.parse().map_err(|_| ProblemCode::NotFound)?;
    let picture = Picture::read(bytes).ok();
    let picture = picture.filter(|it| {
        matches!(it.kind, PictureKind::Jpeg | PictureKind::Png)
            && it.width.max(it.height) <= LONGEST_SIDE
    });
    let wrong = || Refusal::fields(&[("picture", FieldCode::WrongForm)]);
    let picture = picture.ok_or_else(wrong)?;
    let file = FileRow {
        id: ask.new_id()?,
        kind: MediaKind::Picture(picture.kind),
        bytes: u32::try_from(picture.bytes.len()).map_err(|_| ProblemCode::TooLarge)?,
        mark: mark(&picture.bytes),
        clip: None,
    };
    let mut before = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        before = about(&media_id, repos);
        Ok(())
    })?;
    let before = before?;
    if !picture.has_shape_of(before.width, before.height) {
        return Err(wrong().into());
    }
    if before.small_address.is_some() {
        return Ok(before);
    }
    let whole = FilePart {
        file: file.id.clone(),
        number: 0,
    };
    let Written::Done(()) = files.put(&whole, picture.bytes).await else {
        return Err(ProblemCode::ServiceUnavailable.into());
    };
    let mut kept = Err(DbFault::Unavailable.into());
    store.change(&mut |repos| {
        kept = keep(&media_id, &file, repos, ask);
        Ok(if matches!(kept, Ok(true)) {
            Ending::Keep
        } else {
            Ending::Undo
        })
    })?;
    if !matches!(kept, Ok(true)) {
        // Nothing knows of it. If this fails too, it only takes room.
        let _tried = files.delete(&whole).await;
    }
    kept?;
    let mut now = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        now = about(&media_id, repos);
        Ok(())
    })?;
    now
}

fn about(id: &Id<MediaItem>, repos: &dyn Repos) -> Result<MediaInfo, Stop> {
    let row = media(id, repos)?;
    if row.file.clip.is_some() {
        return Err(ProblemCode::NotFound.into());
    }
    Ok(info(row))
}

/// Whether it was kept. Not if another one came while its bytes were on their way.
fn keep(
    id: &Id<MediaItem>,
    file: &FileRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    if about(id, repos)?.small_address.is_some() {
        return Ok(false);
    }
    repos.media().set_small(id, file, ask.now)?;
    note(id, repos, ask)?;
    Ok(true)
}

/// The file of the small copy, for someone who may see it.
pub fn find_file(store: &dyn Store, ask: &Ask<'_>, media_id: &str) -> Result<FileRow, Failed> {
    look_for(store, ask, media_id, |id, repos| {
        media(id, repos)?;
        Ok(repos.media().small(id)?.ok_or(ProblemCode::NotFound)?)
    })
}
