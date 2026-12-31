//! What staff write down about a client. It counts for the whole company, as the list of clients
//! does, unless the client never came to the owner of a studio. Each reads only what is for them.

use jiff::SignedDuration;
use openmind_contract::me::Done;
use openmind_contract::notes::{
    ChangeNote, ListNotes, NoteContent, NoteInfo, NoteWritten, Notes, RemoveNote, WriteNote,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Note, Person, Studio};
use openmind_core::note::{Audience, Reader, Work};
use openmind_ports::decide::{About, Writing};
use openmind_ports::repos::notes::{Author, NoteRow};
use openmind_ports::repos::{DomainEvent, Repos, Saved};

use crate::about::{self, care_of};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::booking::sees_who_comes;
use crate::form::Form;
use crate::people::known;
use crate::plan::setting;
use crate::run::require;

/// So long after a visit an instructor still has to do with a client.
pub const DAY: SignedDuration = SignedDuration::from_hours(24);
const LONGEST_NOTE: usize = 2000;
/// Nobody reads more about one client.
const MOST_NOTES: u32 = 500;

fn is_program(actor: &Actor) -> bool {
    match actor {
        Actor::Agent { .. } => true,
        Actor::Visitor | Actor::Person { .. } | Actor::OnSite { .. } | Actor::Job(_) => false,
    }
}

/// How the person who asks stands to a client whom they teach, or not.
pub fn standing(teaches_them: bool, place: &Scope, ask: &Ask<'_>) -> Reader {
    let may = |permission| {
        let need = Need::Can(permission, place.clone());
        require(ask.actor, &need).is_ok()
    };
    let work = match (
        may(Permission::BookingsEdit),
        may(Permission::PeopleSensitive),
    ) {
        (true, true) => Work::Manager,
        (true, false) => Work::Desk,
        (false, _) => Work::Nothing,
    };
    Reader {
        work,
        teaches_them,
        is_program: is_program(ask.actor),
    }
}

/// The same for this client. Instructors have to do with their own clients, from
/// the booking until a day after the visit. For whoever has nothing to do with them, the client is
/// not there.
pub fn reader(
    client: &Id<Person>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Reader, Stop> {
    let since = ask.now.checked_sub(DAY).unwrap_or(ask.now);
    let teaches_them = repos.forms().teaches(ask.person()?, client, since)?;
    let reader = standing(teaches_them, &care_of(client, studio, repos)?, ask);
    let is_theirs = reader.has_to_do_with_them();
    Ok(is_theirs.then_some(reader).ok_or(ProblemCode::NotFound)?)
}

fn info(row: NoteRow, reader: Reader, ask: &Ask<'_>) -> Result<NoteInfo, Stop> {
    Ok(NoteInfo {
        can_change: may_change(&row, reader, ask)?,
        note_id: row.id,
        content: NoteContent {
            text: row.body,
            audience: row.audience,
            sensitive: row.sensitive,
            pinned: row.pinned,
        },
        author: row.author.map(|author| author.name),
        written_at: row.written_at,
        version: row.version,
    })
}

/// Whoever wrote it, and managers.
fn may_change(row: &NoteRow, reader: Reader, ask: &Ask<'_>) -> Result<bool, Stop> {
    let caller = ask.person()?;
    let is_own = row.author.as_ref().map(|author| &author.person) == Some(caller);
    Ok(is_own || reader.may_read(Audience::Managers, false))
}

impl Query for ListNotes {
    type Answer = Notes;
    const FACTS: Facts = Facts {
        name: "list_notes",
        path: "/api/v1/people/notes",
        title: "Notes about a client",
        description: "What staff wrote down about a client, as far as it is for the person who asks. Notes about health are never given to programs.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_visitor(Some(&self.person_id), &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Notes, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let reader = reader(&self.person_id, &self.studio_id, repos, ask)?;
        let person = known(&self.person_id, repos)?.id;
        let mut rows = repos.notes().about(&person, MOST_NOTES)?;
        let all = rows.len();
        rows.retain(|row| reader.may_read(row.audience, row.sensitive));
        Ok(Notes {
            some_hidden: rows.len() < all && !reader.is_program,
            items: rows
                .into_iter()
                .map(|row| info(row, reader, ask))
                .collect::<Result<_, _>>()?,
        })
    }
}

fn checked(content: &NoteContent) -> Result<String, Refusal> {
    let mut form = Form::default();
    let text = form.lines("content.text", &content.text, LONGEST_NOTE);
    form.must_be_there("content.text", &text);
    form.finish()?;
    Ok(text)
}

fn note_change(person: Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::NotesChanged { person };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn example_content() -> NoteContent {
    NoteContent {
        text: "Likes a place near the door".to_owned(),
        audience: Audience::AllStaff,
        sensitive: false,
        pinned: true,
    }
}

impl Command for WriteNote {
    type Done = NoteWritten;
    const FACTS: Facts = Facts {
        name: "write_note",
        path: "/api/v1/people/notes/write",
        title: "Write a note about a client",
        description: "Writes something down about a client, for all staff, for instructors or for managers. The client does not see it. Mark it as sensitive if it is about their health.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            content: example_content(),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_visitor(Some(&self.person_id), &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<NoteWritten, Stop> {
        setting(&self.studio_id, repos, ask)?;
        reader(&self.person_id, &self.studio_id, repos, ask)?;
        let person = known(&self.person_id, repos)?.id;
        let row = NoteRow {
            id: ask.new_id()?,
            person: person.clone(),
            studio: self.studio_id.clone(),
            body: checked(&self.content)?,
            audience: self.content.audience,
            sensitive: self.content.sensitive,
            pinned: self.content.pinned,
            author: Some(Author {
                person: ask.person()?.clone(),
                name: String::new(),
            }),
            written_at: ask.now,
            version: 1,
        };
        repos.notes().add(&row)?;
        note_change(person, repos, ask)?;
        Ok(NoteWritten { note_id: row.id })
    }
}

/// A note that the person who asks may change. One they may not read is not there for them.
fn changeable(
    note: &Id<Note>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<NoteRow, Stop> {
    setting(studio, repos, ask)?;
    let row = repos.notes().get(note)?.ok_or(ProblemCode::NotFound)?;
    let reader = reader(&row.person, studio, repos, ask)?;
    if !reader.may_read(row.audience, row.sensitive) {
        return Err(ProblemCode::NotFound.into());
    }
    if !may_change(&row, reader, ask)? {
        return Err(ProblemCode::NotAllowed.into());
    }
    Ok(row)
}

/// A note, for the rules of who may do what.
fn of_note(
    note: &Id<Note>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<About, Stop> {
    let row = repos.notes().get(note)?;
    let about = about::of_visitor(row.as_ref().map(|row| &row.person), studio, repos, ask)?;
    Ok(About {
        writing: row.map(|row| Writing {
            author: row.author.map(|author| author.person),
            audience: row.audience,
            is_sensitive: row.sensitive,
        }),
        ..about
    })
}

impl Command for ChangeNote {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_note",
        path: "/api/v1/people/notes/change",
        title: "Change a note",
        description: "Replaces what a note says, whom it is for, and whether it is pinned. Only whoever wrote it and managers can.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            note_id: Id::example(1),
            content: example_content(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        of_note(&self.note_id, &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = changeable(&self.note_id, &self.studio_id, repos, ask)?;
        let row = NoteRow {
            body: checked(&self.content)?,
            audience: self.content.audience,
            sensitive: self.content.sensitive,
            pinned: self.content.pinned,
            version: self.version,
            ..row
        };
        if repos.notes().change(&row)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        note_change(row.person, repos, ask)
    }
}

impl Command for RemoveNote {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_note",
        path: "/api/v1/people/notes/remove",
        title: "Remove a note",
        description: "Deletes a note for good. Only whoever wrote it and managers can.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            note_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        of_note(&self.note_id, &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = changeable(&self.note_id, &self.studio_id, repos, ask)?;
        repos.notes().remove(&row.id)?;
        note_change(row.person, repos, ask)
    }
}
