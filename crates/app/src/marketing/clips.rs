//! Taking in a clip. It is too long for one request, so it comes in parts. When all are here, its
//! index is read and cleaned, and only then it is in the list.

use std::num::NonZeroU32;

use jiff::SignedDuration;
use openmind_contract::me::Done;
use openmind_contract::media::{ClipStarted, MediaInfo, StartClip};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need};
use openmind_core::clip::{Clip, ClipKind, HEAD, Head};
use openmind_core::id::{Id, StoredFile};
use openmind_core::media::{MediaKind, mark};
use openmind_core::sign_in::after;
use openmind_core::social::PeopleShown;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::files::Files;
use openmind_ports::repos::marketing::Kept;
use openmind_ports::repos::media::{
    ClipFacts, FileRow, MediaRow, PartRow, PartState, UploadRow, UploadState,
};
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::Written;

use super::makes;
use super::media::{info, note, outcome, same_as};
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, Stop};
use crate::actions::Outcome;
use crate::effects::delete;
use crate::form::{Form, LONGEST_NAME};
use crate::parts::Parts;
use crate::run::allow;

/// Where the parts of a clip come in. They are no JSON, so this is no action.
pub const PART_ADDRESS: &str = "/api/v1/marketing/media/clips/part";
/// Where one says that all parts are here.
pub const FINISH_ADDRESS: &str = "/api/v1/marketing/media/clips/finish";
/// Fits in memory a few times over, and is sent again quickly when the line breaks.
pub const PART: NonZeroU32 = NonZeroU32::new(8 * 1024 * 1024).unwrap();
/// More than any network takes for a short clip.
const LARGEST_CLIP: u32 = 500_000_000;
/// The index of an hour is shorter.
const LARGEST_INDEX: u64 = 8 * 1024 * 1024;
/// A video has a handful.
const MOST_BOXES: usize = 100;
/// After that, what came of a clip is deleted.
const TIME_TO_SEND: SignedDuration = SignedDuration::from_hours(24);
/// No part is on its way for longer.
const LONGEST_PART: SignedDuration = SignedDuration::from_mins(10);
const KEEP_TRYING: SignedDuration = SignedDuration::from_hours(24 * 30);

pub(crate) const PART_FACTS: Facts = Facts {
    name: "send_clip_part",
    path: PART_ADDRESS,
    title: "Send a part of a clip",
    description: "Takes in one part of a clip that was started.",
    from: CalledFrom::OwnPages,
    scope: Some(ApiScope::Draft),
};
pub(crate) const FINISH_FACTS: Facts = Facts {
    name: "finish_clip",
    path: FINISH_ADDRESS,
    title: "Finish a clip",
    description: "Says that all parts of a clip are here.",
    from: CalledFrom::OwnPages,
    scope: Some(ApiScope::Draft),
};

impl Command for StartClip {
    type Done = ClipStarted;
    const FACTS: Facts = Facts {
        name: "start_clip",
        path: "/api/v1/marketing/media/clips/start",
        title: "Start a clip",
        description: "Begins to take in an MP4 or MOV video. Says in how many parts to send it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            title: "One minute of stretching".to_owned(),
            bytes: 30_000_000,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClipStarted, Stop> {
        let mut form = Form::default();
        let title = form.text("title", &self.title, LONGEST_NAME);
        form.check("bytes", (1..=LARGEST_CLIP).contains(&self.bytes));
        form.finish()?;
        let upload = UploadRow {
            file: ask.new_id()?,
            title,
            bytes: self.bytes,
            part_bytes: PART,
            state: UploadState::Open,
        };
        repos.uploads().add(&upload)?;
        let file = &upload.file;
        let run_after = after(ask.now, TIME_TO_SEND);
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("give_up_clip:{file}"),
            lane: format!("file:{file}"),
            effect: Effect::GiveUpClip(file.clone()),
            merchant: None,
            run_after,
            give_up_at: after(run_after, KEEP_TRYING),
        };
        repos.effects().add(&effect, ask.now)?;
        Ok(ClipStarted {
            part_bytes: PART.get(),
            parts: upload.parts(),
            upload_id: upload.file,
        })
    }
}

/// Runs `change` in one transaction, which is kept only if it went well.
pub(crate) fn change<T>(
    store: &dyn Store,
    mut change: impl FnMut(&dyn Repos) -> Result<T, Stop>,
) -> Result<T, Stop> {
    let mut made = Err(DbFault::Unavailable.into());
    store.change(&mut |repos| {
        made = change(repos);
        Ok(if made.is_ok() {
            Ending::Keep
        } else {
            Ending::Undo
        })
    })?;
    made
}

fn open(repos: &dyn Repos, file: &Id<StoredFile>) -> Result<UploadRow, Stop> {
    let upload = repos.uploads().get(file)?;
    let upload = upload.filter(|upload| upload.state == UploadState::Open);
    Ok(upload.ok_or(ProblemCode::NotFound)?)
}

fn parts(upload: &UploadRow) -> Parts {
    Parts {
        file: upload.file.clone(),
        bytes: upload.bytes,
        part_bytes: upload.part_bytes,
    }
}

/// Takes in one part. The same one again does no harm.
pub async fn take_part(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    (upload_id, number): (&str, &str),
    bytes: Vec<u8>,
) -> Outcome {
    let taken = async {
        allow(ask, &PART_FACTS, &makes())?;
        let file = upload_id.parse().map_err(|_| ProblemCode::NotFound)?;
        let number = number.parse().map_err(|_| ProblemCode::NotFound)?;
        let length = u32::try_from(bytes.len()).map_err(|_| ProblemCode::TooLarge)?;
        let expect = |repos: &dyn Repos| expect_part(repos, &file, (number, length), ask);
        let Some(parts) = change(store, expect)? else {
            return Ok(Done {});
        };
        let put = parts.put(files, number, bytes).await;
        let here = PartRow {
            state: PartState::Here,
            since: ask.now,
        };
        change(store, |repos| {
            open(repos, &file)?;
            // One that failed is on its way no more, so it can be sent again at once.
            let noted = match put {
                Ok(()) => repos.uploads().set_part(&file, number, &here),
                Err(_) => repos.uploads().forget_part(&file, number),
            };
            Ok(noted?)
        })?;
        put?;
        Ok(Done {})
    };
    outcome(taken.await, ask)
}

/// Notes that a part is on its way. `None` when it is here already. No two are on their way at
/// once: the slower one could write over the clip after it was cleaned.
fn expect_part(
    repos: &dyn Repos,
    file: &Id<StoredFile>,
    (number, length): (u32, u32),
    ask: &Ask<'_>,
) -> Result<Option<Parts>, Stop> {
    let parts = parts(&open(repos, file)?);
    if parts.length(number) != Some(length) {
        return Err(Refusal::fields(&[("part", FieldCode::WrongForm)]).into());
    }
    if let Some(part) = repos.uploads().part(file, number)? {
        if part.state == PartState::Here {
            return Ok(None);
        }
        if ask.now < after(part.since, LONGEST_PART) {
            return Err(ProblemCode::WrongMoment.into());
        }
    }
    let part = PartRow {
        state: PartState::Coming,
        since: ask.now,
    };
    repos.uploads().set_part(file, number, &part)?;
    Ok(Some(parts))
}

/// Reads and cleans a clip whose parts are all here, and puts it in the list. Once more gives the
/// same clip.
pub async fn finish(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    upload_id: &str,
) -> Outcome {
    outcome(finished((store, files), ask, upload_id).await, ask)
}

async fn finished(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    upload_id: &str,
) -> Result<MediaInfo, Stop> {
    allow(ask, &FINISH_FACTS, &makes())?;
    let file = upload_id.parse().map_err(|_| ProblemCode::NotFound)?;
    let (upload, done) = change(store, |repos| {
        if let Some(done) = repos.media().of_file(&file)? {
            return Ok((None, Some(done)));
        }
        let upload = open(repos, &file)?;
        if repos.uploads().parts_here(&file)? < upload.parts() {
            return Err(ProblemCode::WrongMoment.into());
        }
        Ok((Some(upload), None))
    })?;
    let upload = match (upload, done) {
        (_, Some(done)) => return Ok(info(done)),
        (Some(upload), None) => upload,
        (None, None) => return Err(ProblemCode::NotFound.into()),
    };
    let read = clean(&parts(&upload), files).await?;
    let row = MediaRow {
        id: ask.new_id()?,
        file: FileRow {
            id: upload.file,
            kind: MediaKind::Clip(read.kind),
            bytes: upload.bytes,
            mark: read.mark,
            clip: Some(ClipFacts {
                seconds: read.clip.seconds(),
                part_bytes: upload.part_bytes,
            }),
        },
        title: upload.title,
        alt_text: String::new(),
        people: PeopleShown::NotAskedYet,
        credit: String::new(),
        tags: Vec::new(),
        width: read.clip.width,
        height: read.clip.height,
        has_small: false,
        kept: Kept::Yes,
        version: 1,
    };
    change(store, |repos| keep(&row, repos, ask)).map(info)
}

fn keep(row: &MediaRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MediaRow, Stop> {
    if let Some(done) = repos.media().of_file(&row.file.id)? {
        return Ok(done);
    }
    open(repos, &row.file.id)?;
    // What came now is given up when its time is over.
    if let Some(same) = same_as(row, repos)? {
        return Ok(same);
    }
    repos.uploads().remove(&row.file.id)?;
    repos.media().add(row, ask.now)?;
    note(&row.id, repos, ask)?;
    Ok(row.clone())
}

struct Read {
    kind: ClipKind,
    clip: Clip,
    mark: String,
}

fn no_clip() -> Stop {
    Refusal::fields(&[("clip", FieldCode::WrongForm)]).into()
}

/// Reads the index of a clip, and blanks what the file should not tell.
async fn clean(parts: &Parts, files: &dyn Files) -> Result<Read, Stop> {
    let first = parts.read(files, 0..16).await?;
    let kind = ClipKind::read(&first).ok_or_else(no_clip)?;
    let boxes = boxes(parts, files).await?;
    let mut found = None;
    for (from, head) in boxes {
        let is_index = head.name == *b"moov";
        if !is_index && !head.is_talk() {
            continue;
        }
        if head.size > LARGEST_INDEX || (is_index && found.is_some()) {
            return Err(no_clip());
        }
        let mut bytes = parts
            .read(files, from..from.saturating_add(head.size))
            .await?;
        if is_index {
            let clip = Clip::read(&mut bytes).map_err(|_| no_clip())?;
            found = Some((clip, mark(&bytes)));
        } else {
            head.blank(&mut bytes);
        }
        parts.write(files, from, &bytes).await?;
    }
    let (clip, mark) = found.ok_or_else(no_clip)?;
    Ok(Read { kind, clip, mark })
}

/// Where each box of the file begins.
async fn boxes(parts: &Parts, files: &dyn Files) -> Result<Vec<(u64, Head)>, Stop> {
    let end = u64::from(parts.bytes);
    let head = u64::try_from(HEAD).unwrap_or(u64::MAX);
    let mut boxes = Vec::new();
    let mut from = 0_u64;
    while from < end {
        let bytes = parts.read(files, from..from.saturating_add(head)).await?;
        let head = Head::read(&bytes, end.saturating_sub(from)).ok_or_else(no_clip)?;
        boxes.push((from, head));
        if boxes.len() > MOST_BOXES {
            return Err(no_clip());
        }
        from = from.saturating_add(head.size);
    }
    Ok(boxes)
}

/// Deletes what came of a clip that is not in the list by now.
pub(crate) async fn give_up(
    (store, files): (&dyn Store, &dyn Files),
    file: &Id<StoredFile>,
) -> Result<Written<()>, DbFault> {
    let mut upload = None;
    store.change(&mut |repos| {
        upload = repos.uploads().get(file)?;
        repos.uploads().give_up(file)?;
        Ok(Ending::Keep)
    })?;
    let Some(upload) = upload else {
        return Ok(Written::Done(()));
    };
    let deleted = delete(files, file, upload.parts()).await;
    if deleted == Written::Done(()) {
        store.change(&mut |repos| {
            repos.uploads().remove(file)?;
            Ok(Ending::Keep)
        })?;
    }
    Ok(deleted)
}
