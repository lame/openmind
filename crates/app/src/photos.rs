//! Photos of people. Staff see who is in front of them, and check them in. Nothing is worked out from
//! a face: a person looks at it, and no program gets it.

use jiff::SignedDuration;
use openmind_contract::me::Done;
use openmind_contract::photos::{
    ListMyPhotos, MyPhoto, MyPhotos, PhotoKept, RemoveMyPhoto, RemovePhoto,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Need, Permission};
use openmind_core::id::{Id, Person, StoredFile};
use openmind_core::media::{MediaKind, mark};
use openmind_core::picture::Picture;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::media::FileRow;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use openmind_ports::service::Written;

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::actions::{Failed, Outcome};
use crate::family::on_behalf_of;
use crate::marketing::media::{delete, delete_at, keep_after_all, outcome};
use crate::notes::DAY;
use crate::people::known;
use crate::run::{allow, failed, require};

/// Where staff load a photo from and send one to. Its bytes are no JSON, so these are no actions.
pub const ADDRESS: &str = "/api/v1/people/photo";
/// The same for people themselves and those they look after.
pub const MY_ADDRESS: &str = "/api/v1/me/photo";
/// The app makes a picture of 480 by 480 before it sends it.
const LONGEST_SIDE: u32 = 640;
/// How long the bytes of a photo may take to arrive, before they are deleted again.
pub(crate) const UNTIL_KEPT: SignedDuration = SignedDuration::from_mins(10);

pub(crate) const UPLOAD: Facts = Facts {
    name: "upload_photo",
    path: ADDRESS,
    title: "Add the photo of a client",
    description: "Takes in a small JPEG, PNG or WebP picture of a client, in place of the one that was there.",
    from: CalledFrom::OwnPages,
    scope: None,
};
pub(crate) const SHOW: Facts = Facts {
    name: "show_photo",
    path: ADDRESS,
    title: "Show the photo of a client",
    description: "The bytes of a photo. Instructors see those of their own clients.",
    from: CalledFrom::OwnPages,
    scope: None,
};
pub(crate) const UPLOAD_MINE: Facts = Facts {
    name: "upload_my_photo",
    path: MY_ADDRESS,
    title: "Add my photo",
    description: "Takes in a small JPEG, PNG or WebP picture of the person who asks, or of someone they look after.",
    from: CalledFrom::OwnPages,
    scope: None,
};
pub(crate) const SHOW_MINE: Facts = Facts {
    name: "show_my_photo",
    path: MY_ADDRESS,
    title: "Show my photo",
    description: "The bytes of the photo of the person who asks, or of someone they look after.",
    from: CalledFrom::OwnPages,
    scope: None,
};

pub(crate) fn sees() -> Need {
    Need::AnyOf(vec![
        Need::CanSomewhere(Permission::PeopleView),
        Need::CanSomewhere(Permission::ScheduleView),
    ])
}

pub(crate) fn keeps() -> Need {
    Need::CanSomewhere(Permission::PeopleEdit)
}

/// Who asks for a photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Staff,
    Themselves,
}

impl Side {
    /// Who asks at this address.
    pub fn at(path: &str) -> Self {
        if path == ADDRESS {
            Self::Staff
        } else {
            Self::Themselves
        }
    }
}

/// A new photo has a new address, so a browser may keep what it loaded.
fn address(side: Side, person: &Id<Person>, file: &Id<StoredFile>) -> String {
    let address = match side {
        Side::Staff => ADDRESS,
        Side::Themselves => MY_ADDRESS,
    };
    format!("{address}?person_id={person}&photo_id={file}")
}

/// Where staff load the photo of someone from, if there is one.
pub(crate) fn for_staff(person: &Id<Person>, file: Option<&Id<StoredFile>>) -> Option<String> {
    file.map(|file| address(Side::Staff, person, file))
}

/// An empty name stands for the one who asks.
fn named(text: &str) -> Result<Option<Id<Person>>, Stop> {
    if text.is_empty() {
        return Ok(None);
    }
    Ok(Some(text.parse().map_err(|_| ProblemCode::NotFound)?))
}

/// Whose photo may be changed.
fn changeable(
    side: Side,
    person: Option<&Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    match side {
        Side::Staff => Ok(known(person.ok_or(ProblemCode::NotFound)?, repos)?.id),
        Side::Themselves => on_behalf_of(person, repos, ask),
    }
}

/// Whether the person who asks may look up everyone.
pub(crate) fn looks_up(ask: &Ask<'_>) -> bool {
    require(ask.actor, &Need::CanSomewhere(Permission::PeopleView)).is_ok()
}

/// Whose photo may be seen. Whoever may not look people up sees those whom they teach.
fn visible(
    side: Side,
    person: Option<&Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    let person = changeable(side, person, repos, ask)?;
    if side == Side::Themselves || looks_up(ask) {
        return Ok(person);
    }
    let since = ask.now.checked_sub(DAY).unwrap_or(ask.now);
    let teaches = repos.forms().teaches(ask.person()?, &person, since)?;
    Ok(teaches.then_some(person).ok_or(ProblemCode::NotFound)?)
}

/// Takes in a photo in place of the one that is there. The same one again changes nothing.
pub async fn upload(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    (side, person): (Side, &str),
    bytes: &[u8],
) -> Outcome {
    outcome(
        take_in((store, files), ask, (side, person), bytes).await,
        ask,
    )
}

fn read(bytes: &[u8], ask: &Ask<'_>) -> Result<(FileRow, Vec<u8>), Stop> {
    let picture = Picture::read(bytes).ok();
    let picture = picture.filter(|it| it.width.max(it.height) <= LONGEST_SIDE);
    let wrong = || Refusal::fields(&[("picture", FieldCode::WrongForm)]);
    let picture = picture.ok_or_else(wrong)?;
    let file = FileRow {
        id: ask.new_id()?,
        kind: MediaKind::Picture(picture.kind),
        bytes: u32::try_from(picture.bytes.len()).map_err(|_| ProblemCode::TooLarge)?,
        mark: mark(&picture.bytes),
        clip: None,
    };
    Ok((file, picture.bytes))
}

/// All of it, or nothing.
pub(crate) fn change<T>(
    store: &dyn Store,
    mut body: impl FnMut(&dyn Repos) -> Result<T, Stop>,
) -> Result<T, Stop> {
    let mut done = Err(DbFault::Unavailable.into());
    store.change(&mut |repos| {
        done = body(repos);
        Ok(if done.is_ok() {
            Ending::Keep
        } else {
            Ending::Undo
        })
    })?;
    done
}

async fn take_in(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    (side, person): (Side, &str),
    bytes: &[u8],
) -> Result<PhotoKept, Stop> {
    match side {
        Side::Staff => allow(ask, &UPLOAD, &keeps())?,
        Side::Themselves => allow(ask, &UPLOAD_MINE, &Need::SignedIn)?,
    }
    let person = named(person)?;
    let (file, bytes) = read(bytes, ask)?;
    // Until someone's record names the file, it is one to delete. So whatever happens from here on, no
    // face is left behind that nobody knows of.
    change(store, |repos| {
        changeable(side, person.as_ref(), repos, ask)?;
        let soon = after(ask.now, UNTIL_KEPT);
        delete_at(file.clone(), soon, repos, ask)
    })?;
    let whole = FilePart {
        file: file.id.clone(),
        number: 0,
    };
    let Written::Done(()) = files.put(&whole, bytes).await else {
        return Err(ProblemCode::ServiceUnavailable.into());
    };
    let (person, now) = change(store, |repos| {
        keep((side, person.as_ref()), &file, repos, ask)
    })?;
    Ok(PhotoKept {
        photo: address(side, &person, &now),
    })
}

/// Whose photo it is, and which one they have now.
fn keep(
    (side, person): (Side, Option<&Id<Person>>),
    file: &FileRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(Id<Person>, Id<StoredFile>), Stop> {
    let person = changeable(side, person, repos, ask)?;
    // They may have been erased, or joined into another record, while the bytes were on their way.
    known(&person, repos)?;
    let before = repos.photos().photo(&person)?;
    if let Some(same) = before.filter(|before| before.mark == file.mark) {
        return Ok((person, same.id));
    }
    if !keep_after_all(&file.id, repos)? {
        return Err(ProblemCode::ServiceUnavailable.into());
    }
    forget(&person, repos, ask)?;
    repos.photos().add_photo(&person, file, ask.now)?;
    note(&person, repos, ask)?;
    Ok((person, file.id.clone()))
}

fn note(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let event = DomainEvent::PersonChanged {
        person: person.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}

/// Deletes the photo of someone for good. Whether there was one.
pub(crate) fn forget(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    let Some(file) = repos.photos().photo(person)? else {
        return Ok(false);
    };
    repos.photos().remove_photo(person)?;
    delete(file, repos, ask)?;
    Ok(true)
}

/// The file of a photo, for someone who may see it.
pub fn find_file(
    store: &dyn Store,
    ask: &Ask<'_>,
    (side, person, photo): (Side, &str, &str),
) -> Result<FileRow, Failed> {
    let found = || {
        match side {
            Side::Staff => allow(ask, &SHOW, &sees())?,
            Side::Themselves => allow(ask, &SHOW_MINE, &Need::SignedIn)?,
        }
        let person = named(person)?;
        let mut found = Err(DbFault::Unavailable.into());
        store.look(&mut |repos| {
            found = visible(side, person.as_ref(), repos, ask)
                .and_then(|person| Ok(repos.photos().photo(&person)?));
            Ok(())
        })?;
        let file = found?.filter(|file| file.id.as_str() == photo);
        Ok(file.ok_or(ProblemCode::NotFound)?)
    };
    found().map_err(|stop: Stop| failed(stop, ask))
}

fn remove(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    if forget(person, repos, ask)? {
        note(person, repos, ask)?;
    }
    Ok(Done {})
}

impl Command for RemovePhoto {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_photo",
        path: "/api/v1/people/photo/remove",
        title: "Remove the photo of a client",
        description: "Deletes the photo of a client for good.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        keeps()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        remove(&known(&self.person_id, repos)?.id, repos, ask)
    }
}

impl Command for RemoveMyPhoto {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_my_photo",
        path: "/api/v1/me/photo/remove",
        title: "Remove my photo",
        description: "Deletes the photo of the person who asks, or of someone they look after, for good. Also one that the studio took.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        remove(&person, repos, ask)
    }
}

impl Query for ListMyPhotos {
    type Answer = MyPhotos;
    const FACTS: Facts = Facts {
        name: "list_my_photos",
        path: "/api/v1/me/photos",
        title: "My photo",
        description: "The photo that the studio has of the person who asks, and of each person they look after.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyPhotos, Stop> {
        let caller = ask.person()?;
        let own = repos.people().name(caller)?.ok_or(ProblemCode::NotFound)?;
        let others = repos.directory().dependents(caller)?.into_iter();
        let others = others.filter(|row| row.can_book);
        let all = std::iter::once((caller.clone(), own))
            .chain(others.map(|row| (row.dependent, row.name)));
        let items = all.map(|(person, name)| {
            let file = repos.photos().photo(&person)?;
            Ok(MyPhoto {
                photo: file.map(|file| address(Side::Themselves, &person, &file.id)),
                person_id: person,
                given_name: name.given,
                family_name: name.family,
            })
        });
        Ok(MyPhotos {
            items: items.collect::<Result<_, DbFault>>()?,
        })
    }
}
