//! Pictures and clips for posts: described, shown to staff and removed. Pictures are also taken in
//! here, clips in `clips`.

use openmind_contract::typed::Line;
use std::ops::RangeInclusive;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::media::{ChangeMedia, MediaInfo, MediaList, RemoveMedia};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Actor, ApiScope, Need, Permission};
use openmind_core::id::{Id, MediaItem, StoredFile};
use openmind_core::media::{MediaKind, mark, tags};
use openmind_core::picture::Picture;
use openmind_core::sign_in::after;
use openmind_core::social::{PeopleShown, PostMedia};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::marketing::Kept;
use openmind_ports::repos::media::{FileRow, MediaRow};
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use openmind_ports::service::Written;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{email_pictures, kept, makes, small};
use crate::about;
use crate::action::{
    Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, SessionChange, Stop,
};
use crate::actions::{Answer, Failed, Outcome};
use crate::form::{Form, LONGEST_NAME};
use crate::parts::Parts;
use crate::run::{allow, failed};

/// Where the bytes of a picture come in and go out. They are no JSON, so they are no actions.
pub const ADDRESS: &str = "/api/v1/marketing/media/file";
/// More than a phone makes of a photo, and little enough to hold in memory.
pub const LARGEST_PICTURE: usize = openmind_core::media::LARGEST_FILE_PART;
const KEEP_TRYING: SignedDuration = SignedDuration::from_hours(24 * 30);

pub(crate) const UPLOAD: Facts = Facts {
    name: "upload_picture",
    path: ADDRESS,
    title: "Add a picture",
    description: "Takes in a JPEG, PNG or WebP picture.",
    from: CalledFrom::OwnPages,
    scope: Some(ApiScope::Draft),
};
pub(crate) const SHOW: Facts = Facts {
    name: "show_picture",
    path: ADDRESS,
    title: "Show a picture",
    description: "The bytes of a picture.",
    from: CalledFrom::OwnPages,
    scope: Some(ApiScope::ReadStudio),
};

pub(super) fn note(media: &Id<MediaItem>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::MediaChanged {
        media: media.clone(),
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

pub(super) fn info(row: MediaRow) -> MediaInfo {
    let fits_email = email_pictures::fits_an_email(&row);
    MediaInfo {
        address: format!("{ADDRESS}?media_id={}", row.id),
        small_address: row
            .has_small
            .then(|| format!("{}?media_id={}", small::ADDRESS, row.id)),
        media_id: row.id,
        title: row.title,
        alt_text: row.alt_text,
        people: row.people,
        credit: row.credit,
        tags: row.tags,
        media_type: row.file.kind.media_type().to_owned(),
        seconds: row.file.clip.map(|clip| clip.seconds),
        width: row.width,
        height: row.height,
        fits_email,
        version: row.version,
    }
}

/// One that was not removed.
pub(super) fn media(id: &Id<MediaItem>, repos: &dyn Repos) -> Result<MediaRow, Stop> {
    let row = repos.media().get(id)?;
    let row = row.filter(|row| row.kept == Kept::Yes);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

/// What the networks' rules ask about it.
pub(super) fn facts(row: &MediaRow) -> PostMedia<'_> {
    PostMedia {
        video_seconds: row.file.clip.map(|clip| clip.seconds),
        alt_text: &row.alt_text,
        people: row.people,
    }
}

/// Refuses media that are not there or were removed.
pub(super) fn check_media(ids: &[Id<MediaItem>], repos: &dyn Repos) -> Result<(), Stop> {
    ids.iter().try_for_each(|id| media(id, repos).map(|_| ()))
}

/// Takes in a picture. The same one again gives the one that is there, so to send it twice does no
/// harm. Its bytes are kept before the database knows of it: a picture that is there can be shown.
pub async fn upload(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    title: &str,
    bytes: &[u8],
) -> Outcome {
    outcome(take_in((store, files), ask, title, bytes).await, ask)
}

pub(crate) fn outcome(made: Result<impl Serialize, Stop>, ask: &Ask<'_>) -> Outcome {
    made.and_then(|made| {
        Ok(Answer {
            body: serde_json::to_string(&made).map_err(|_| DbFault::TooLarge)?,
            session: SessionChange::None,
        })
    })
    .map_err(|stop| failed(stop, ask))
}

async fn take_in(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    title: &str,
    bytes: &[u8],
) -> Result<MediaInfo, Stop> {
    allow(ask, &UPLOAD, &makes())?;
    let mut form = Form::default();
    let title = form.text("title", title, LONGEST_NAME);
    let picture = Picture::read(bytes);
    form.check("picture", picture.is_ok());
    form.finish()?;
    let wrong = |_| Refusal::fields(&[("picture", FieldCode::WrongForm)]);
    let picture = picture.map_err(wrong)?;
    let row = MediaRow {
        id: ask.new_id()?,
        file: FileRow {
            id: ask.new_id()?,
            kind: MediaKind::Picture(picture.kind),
            bytes: u32::try_from(picture.bytes.len()).map_err(|_| ProblemCode::TooLarge)?,
            mark: mark(&picture.bytes),
            clip: None,
        },
        title,
        alt_text: String::new(),
        people: PeopleShown::NotAskedYet,
        credit: String::new(),
        tags: Vec::new(),
        width: picture.width,
        height: picture.height,
        has_small: false,
        kept: Kept::Yes,
        version: 1,
    };
    let mut same = None;
    store.look(&mut |repos| {
        same = same_as(&row, repos)?;
        Ok(())
    })?;
    if let Some(same) = same {
        return Ok(info(same));
    }
    let whole = FilePart {
        file: row.file.id.clone(),
        number: 0,
    };
    match files.put(&whole, picture.bytes).await {
        Written::Done(()) => {}
        Written::Maybe(_) | Written::Not(_) => return Err(ProblemCode::ServiceUnavailable.into()),
    }
    let mut kept = Err(DbFault::Unavailable.into());
    store.change(&mut |repos| {
        kept = keep(&row, repos, ask);
        Ok(if kept.is_ok() {
            Ending::Keep
        } else {
            Ending::Undo
        })
    })?;
    if !matches!(&kept, Ok(kept) if kept.id == row.id) {
        // Nothing knows of it. If this fails too, it only takes room.
        let _tried = files.delete(&whole).await;
    }
    kept.map(info)
}

pub(super) fn same_as(row: &MediaRow, repos: &dyn Repos) -> Result<Option<MediaRow>, DbFault> {
    let mut rows = repos.media().list()?.into_iter();
    Ok(rows.find(|other| other.file.mark == row.file.mark))
}

fn keep(row: &MediaRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MediaRow, Stop> {
    // It may have come a second time while its bytes were on their way.
    if let Some(same) = same_as(row, repos)? {
        return Ok(same);
    }
    repos.media().add(row, ask.now)?;
    note(&row.id, repos, ask)?;
    Ok(row.clone())
}

/// The file of a picture or clip, for someone who may see it.
pub fn find_file(store: &dyn Store, ask: &Ask<'_>, media_id: &str) -> Result<FileRow, Failed> {
    look_for(store, ask, media_id, |id, repos| Ok(media(id, repos)?.file))
}

type FileOf = fn(&Id<MediaItem>, &dyn Repos) -> Result<FileRow, Stop>;

pub(super) fn look_for(
    store: &dyn Store,
    ask: &Ask<'_>,
    media_id: &str,
    which: FileOf,
) -> Result<FileRow, Failed> {
    let found = || {
        allow(ask, &SHOW, &makes())?;
        let id = media_id.parse().map_err(|_| ProblemCode::NotFound)?;
        let mut found = Err(DbFault::Unavailable.into());
        store.look(&mut |repos| {
            found = which(&id, repos);
            Ok(())
        })?;
        found
    };
    found().map_err(|stop: Stop| failed(stop, ask))
}

/// Some of the bytes of a file, from `asked` on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub first: u64,
    pub bytes: Vec<u8>,
}

/// What `asked` names, up to the end of the part it begins in. So one piece always fits in memory,
/// and a player asks for the next.
pub async fn piece(
    files: &dyn Files,
    file: &FileRow,
    asked: RangeInclusive<u64>,
) -> Result<Piece, ProblemCode> {
    let parts = Parts::of(file);
    let first = *asked.start();
    let (number, from) = parts.place(first).ok_or(ProblemCode::NotFound)?;
    let mut bytes = parts.get(files, number).await?;
    let wanted = asked.end().saturating_sub(first).saturating_add(1);
    bytes.drain(..from.min(bytes.len()));
    bytes.truncate(usize::try_from(wanted).unwrap_or(usize::MAX));
    Ok(Piece { first, bytes })
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMedia {}

impl Query for ListMedia {
    type Answer = MediaList;
    const FACTS: Facts = Facts {
        name: "list_media",
        path: "/api/v1/marketing/media",
        title: "Pictures and clips",
        description: "The pictures and clips for posts, the newest first, with their descriptions, tags and whether the people in them agreed to be shown.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<MediaList, Stop> {
        let rows = repos.media().list()?.into_iter();
        Ok(MediaList {
            items: rows.map(info).collect(),
        })
    }
}

/// Whether the change says who is shown, which only a person may say.
fn is_word_of_people(people: PeopleShown, row: &MediaRow) -> bool {
    people != row.people && people != PeopleShown::NotAskedYet
}

/// Whether the change describes anew what clients get in an email, which only a person may do.
fn is_word_to_clients(typed: &str, row: &MediaRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    Ok(typed.trim() != row.alt_text && repos.media().goes_out(&row.id)?)
}

impl Command for ChangeMedia {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_media",
        path: "/api/v1/marketing/media/change",
        title: "Describe a picture or clip",
        description: "Replaces the title, the description for screen readers, the credit, the tags, and whether the people in it agreed to be shown. Only a person may say that they agreed, that nobody is shown, or change the description of a picture in an email that is approved, where it cannot be emptied.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            media_id: Id::example(1),
            title: "Morning light".into(),
            alt_text: "An empty room with twelve mats in the morning sun".into(),
            people: PeopleShown::Nobody,
            credit: String::new().into(),
            tags: vec!["morning light".into()],
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.media().get(&self.media_id)?;
        let Some(row) = row.filter(|row| row.kept == Kept::Yes) else {
            return Ok(About::default());
        };
        let mut about = about::takes(vec![Permission::MarketingEdit], self.risk());
        about.needs_person = is_word_of_people(self.people, &row)
            || is_word_to_clients(self.alt_text.as_typed(), &row, repos)?;
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = media(&self.media_id, repos)?;
        // Only a person can know that people agreed. It may put a picture back on a website.
        let is_word_of_people = is_word_of_people(self.people, &row);
        if is_word_of_people && matches!(ask.actor, Actor::Agent { .. }) {
            return Err(ProblemCode::NeedsPerson.into());
        }
        let mut form = Form::default();
        let tags = tags(self.tags.iter().map(Line::as_typed));
        form.check("tags", tags.is_some());
        let title = form.words("title", &self.title);
        let alt_text = form.words("alt_text", &self.alt_text);
        let goes_out = is_word_to_clients(self.alt_text.as_typed(), &row, repos)?;
        if goes_out && matches!(ask.actor, Actor::Agent { .. }) {
            return Err(ProblemCode::NeedsPerson.into());
        }
        form.check("alt_text", !(goes_out && alt_text.is_empty()));
        let row = MediaRow {
            tags: tags.unwrap_or_default(),
            title,
            alt_text,
            credit: form.words("credit", &self.credit),
            people: self.people,
            version: self.version,
            ..row
        };
        form.finish()?;
        kept(repos.media().change(&row)?)?;
        note(&row.id, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for RemoveMedia {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_media",
        path: "/api/v1/marketing/media/remove",
        title: "Remove a picture or clip",
        description: "Deletes a picture or clip for good. Not one that a post or an email still needs. Emails that went out no longer show it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            media_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = media(&self.media_id, repos)?;
        if repos.media().is_in_use(&row.id)? {
            return Err(ProblemCode::InUse.into());
        }
        repos.media().remove(&row.id, ask.now)?;
        let small = repos.media().small(&row.id)?;
        for file in [Some(row.file), small].into_iter().flatten() {
            delete(file, repos, ask)?;
        }
        note(&row.id, repos, ask)?;
        Ok(Done {})
    }
}

pub(crate) fn delete(file: FileRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    delete_at(file, ask.now, repos, ask)
}

fn deletes(file: &Id<StoredFile>) -> String {
    format!("delete_file:{file}")
}

/// Keeps a file that was to be deleted later. Whether that was still possible.
pub(crate) fn keep_after_all(file: &Id<StoredFile>, repos: &dyn Repos) -> Result<bool, DbFault> {
    repos.effects().take_back(&deletes(file))
}

pub(crate) fn delete_at(
    file: FileRow,
    when: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: deletes(&file.id),
        lane: format!("file:{}", file.id),
        effect: Effect::DeleteFile {
            parts: file.parts(),
            file: file.id,
        },
        merchant: None,
        run_after: when,
        give_up_at: after(when, KEEP_TRYING),
    };
    Ok(repos.effects().add(&effect, ask.now)?)
}
