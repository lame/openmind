//! The paper of a form that was signed by hand, as the desk scanned it. What is on it can be about
//! someone's health, and nobody can take a line out of a picture. So the pages are kept sealed, and
//! whoever may not read a health answer of the form sees none of them.

use jiff::Timestamp;
use openmind_contract::forms::{FormPage, FormScanned, FormToScan, RemoveFormScan};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::form::FormBody;
use openmind_core::id::{FormAnswer, Id, Kind, Person, StoredFile, Studio};
use openmind_core::keys::Purpose;
use openmind_core::media::{LARGEST_FILE_PART, MediaKind, is_pdf, mark};
use openmind_core::picture::Picture;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::forms::{AnswerRow, SignedRow};
use openmind_ports::repos::media::FileRow;
use openmind_ports::repos::{DomainEvent, Repos, Store};
use openmind_ports::service::Written;

use super::signing::{
    MOST_SIGNED, Sees, add, check_active, current, is_on_paper, paper, sees, sees_own, signed,
    titles,
};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::actions::{Failed, Outcome};
use crate::booking::{sees_who_comes, works_the_desk};
use crate::marketing::media::{delete, delete_at, keep_after_all, outcome};
use crate::notes::DAY;
use crate::photos::{UNTIL_KEPT, change};
use crate::plan::setting;
use crate::run::{allow, failed};
use crate::sealed::Sealed;

/// Where staff load a page from and send new ones to. Its bytes are no JSON, so these are no actions.
pub const ADDRESS: &str = "/api/v1/people/forms/scan";
/// The same for clients, who only look.
pub const MY_ADDRESS: &str = "/api/v1/me/forms/scan";
/// All pages that are sent at once.
pub const LARGEST: usize = LARGEST_FILE_PART;
const MOST_PAGES: usize = 30;

pub(crate) const UPLOAD: Facts = Facts {
    name: "scan_form",
    path: ADDRESS,
    title: "Scan a form signed on paper",
    description: "Keeps pages of a form that a client signed on paper, as JPEG, PNG or WebP pictures or as a PDF, and notes the form as signed if it was not.",
    from: CalledFrom::OwnPages,
    scope: None,
};
pub(crate) const SHOW: Facts = Facts {
    name: "show_form_page",
    path: ADDRESS,
    title: "Show a page of a scanned form",
    description: "The bytes of a page. Of a form with health questions only for the instructor of what the client booked, and for staff who may see them.",
    from: CalledFrom::OwnPages,
    scope: None,
};
pub(crate) const SHOW_MINE: Facts = Facts {
    name: "show_my_form_page",
    path: MY_ADDRESS,
    title: "Show a page of a form I signed on paper",
    description: "The bytes of a page of a form of the person who asks, or of someone they look after. A guardian gets none with a health question.",
    from: CalledFrom::OwnPages,
    scope: None,
};

pub(crate) fn scans() -> Need {
    Need::CanSomewhere(Permission::BookingsEdit)
}

pub(crate) fn shows() -> Need {
    Need::AnyOf(vec![
        Need::CanSomewhere(Permission::BookingsEdit),
        Need::CanSomewhere(Permission::ScheduleView),
    ])
}

/// What an address says: which paper the pages are of. Either a form that was noted already, or one
/// that the client has yet to sign.
#[derive(Clone, Copy, Debug)]
pub struct Said<'a> {
    pub studio: &'a str,
    pub answer: &'a str,
    pub person: &'a str,
    pub form: &'a str,
    pub edition: &'a str,
    /// How long each of the pages is that stand one after another in what was sent, with commas.
    pub sizes: &'a str,
}

fn id<K: Kind>(text: &str) -> Result<Id<K>, Stop> {
    Ok(text.parse().map_err(|_| ProblemCode::NotFound)?)
}

fn wrong_pages() -> Stop {
    Refusal::fields(&[("pages", FieldCode::WrongForm)]).into()
}

struct Page {
    file: FileRow,
    bytes: Vec<u8>,
}

/// A picture keeps only what draws it, so not where it was taken.
fn page(bytes: &[u8], ask: &Ask<'_>) -> Result<Page, Stop> {
    let (kind, bytes) = if is_pdf(bytes) {
        (MediaKind::Pdf, bytes.to_vec())
    } else {
        let picture = Picture::read(bytes).map_err(|_| wrong_pages())?;
        (MediaKind::Picture(picture.kind), picture.bytes)
    };
    let file = FileRow {
        id: ask.new_id()?,
        kind,
        bytes: u32::try_from(bytes.len()).map_err(|_| ProblemCode::TooLarge)?,
        mark: mark(&bytes),
        clip: None,
    };
    Ok(Page { file, bytes })
}

fn pages(sizes: &str, mut bytes: &[u8], ask: &Ask<'_>) -> Result<Vec<Page>, Stop> {
    let mut pages = Vec::new();
    for size in sizes.split(',').take(MOST_PAGES + 1) {
        let size = size.parse().map_err(|_| wrong_pages())?;
        let (one, rest) = bytes.split_at_checked(size).ok_or_else(wrong_pages)?;
        bytes = rest;
        pages.push(page(one, ask)?);
    }
    if pages.len() > MOST_PAGES || !bytes.is_empty() {
        return Err(wrong_pages());
    }
    Ok(pages)
}

/// Whether this is the same paper: some of the pages are there already, such as when the answer to
/// the first try was lost, or it was just noted and nobody has scanned it.
fn is_same(
    row: &SignedRow,
    pages: &[Page],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    if row.pages == 0 {
        // An old one may be over before the visit that the form is asked for.
        return Ok(ask.now.duration_since(row.answer.signed_at) < DAY);
    }
    let kept = repos.forms().pages(&row.answer.id)?;
    let has = |page: &Page| kept.iter().any(|file| file.mark == page.file.mark);
    Ok(pages.iter().any(has))
}

/// Which signed form the pages are of, and whether it is a new one.
fn paper_of(
    studio: &Id<Studio>,
    said: Said<'_>,
    pages: &[Page],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(AnswerRow, bool), Stop> {
    setting(studio, repos, ask)?;
    if !said.answer.is_empty() {
        // Any desk may add a page, as it may note the form. It sees no more by that.
        let row = signed(&id(said.answer)?, repos)?.answer;
        check_active(&row.person, repos)?;
        return is_on_paper(&row)
            .then_some((row, false))
            .ok_or_else(|| ProblemCode::WrongMoment.into());
    }
    let (person, form) = (id::<Person>(said.person)?, id(said.form)?);
    check_active(&person, repos)?;
    let edition = said.edition.parse().map_err(|_| ProblemCode::NotFound)?;
    let (_, edition) = current(&form, edition, repos)?;
    for row in repos.forms().signed_by(&person, MOST_SIGNED)? {
        let SignedRow { answer, .. } = &row;
        let is_of_it = answer.form == form && answer.edition == edition.edition;
        if is_of_it && is_on_paper(answer) && is_same(&row, pages, repos, ask)? {
            return Ok((row.answer, false));
        }
    }
    Ok((paper(edition, person, ask)?, true))
}

/// Keeps all of the pages after those that are there, or none. One that is there already takes its
/// own place again, because a restored copy can name a page whose bytes are gone.
pub async fn upload(
    kept: (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    said: Said<'_>,
    bytes: &[u8],
) -> Outcome {
    outcome(take_in(kept, ask, said, bytes).await, ask)
}

async fn take_in(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    said: Said<'_>,
    bytes: &[u8],
) -> Result<FormScanned, Stop> {
    let studio = id::<Studio>(said.studio)?;
    allow(ask, &UPLOAD, &works_the_desk(&studio))?;
    let pages = pages(said.sizes, bytes, ask)?;
    // Until a form names a file, it is one to delete. So whatever happens from here on, no paper is
    // left behind that nobody knows of.
    change(store, |repos| {
        paper_of(&studio, said, &pages, repos, ask)?;
        let soon = after(ask.now, UNTIL_KEPT);
        pages
            .iter()
            .try_for_each(|page| delete_at(page.file.clone(), soon, repos, ask))
    })?;
    let sealed = Sealed::new(files, ask, Purpose::FormPage);
    for page in &pages {
        let whole = whole(&page.file.id);
        let Written::Done(()) = sealed.put(&whole, page.bytes.clone()).await else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
    }
    change(store, |repos| {
        let (answer, is_new) = paper_of(&studio, said, &pages, repos, ask)?;
        if is_new {
            add(&answer, repos, ask)?;
        }
        keep(&answer, &pages, repos, ask)
    })
}

fn whole(file: &Id<StoredFile>) -> FilePart {
    FilePart {
        file: file.clone(),
        number: 0,
    }
}

fn keep(
    answer: &AnswerRow,
    pages: &[Page],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<FormScanned, Stop> {
    let mut kept: Vec<_> = repos.forms().pages(&answer.id)?;
    let before = kept.len();
    for Page { file, .. } in pages {
        if !keep_after_all(&file.id, repos)? {
            return Err(ProblemCode::ServiceUnavailable.into());
        }
        let same = kept.iter().position(|one| one.mark == file.mark);
        if let Some(same) = same {
            let old = kept.swap_remove(same);
            repos.forms().replace_page(&old.id, answer, file, ask.now)?;
            delete(old, repos, ask)?;
        } else {
            repos.forms().add_page(answer, file, ask.now)?;
        }
        kept.push(file.clone());
    }
    if kept.len() > MOST_PAGES {
        return Err(wrong_pages());
    }
    if kept.len() > before {
        let event = DomainEvent::FormScanned {
            person: answer.person.clone(),
            form: answer.form.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    Ok(FormScanned {
        form_answer_id: answer.id.clone(),
        pages: u32::try_from(kept.len()).map_err(|_| ProblemCode::TooLarge)?,
    })
}

/// Who asks for a page: someone who works at this studio, or the client.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Side<'a> {
    Staff(&'a Id<Studio>),
    Themselves,
}

/// Whether the scan of this form is for someone who reads that much of it.
fn is_for(body: &FormBody, sees: Sees) -> bool {
    sees == Sees::Everything || !body.questions.iter().any(|question| question.sensitive)
}

/// The pages of a form as an answer names them, and whether some are kept from whoever asks.
pub(crate) fn listed(
    row: &SignedRow,
    sees: Sees,
    side: Side<'_>,
    repos: &dyn Repos,
) -> Result<(Vec<FormPage>, bool), DbFault> {
    if row.pages == 0 || !is_for(&row.body, sees) {
        return Ok((Vec::new(), row.pages > 0));
    }
    let start = match side {
        Side::Staff(studio) => format!("{ADDRESS}?studio_id={studio}&"),
        Side::Themselves => format!("{MY_ADDRESS}?"),
    };
    let of = &row.answer.id;
    let pages = repos.forms().pages(of)?.into_iter().map(|file| FormPage {
        address: format!("{start}form_answer_id={of}&page_id={}", file.id),
        is_pdf: file.kind == MediaKind::Pdf,
    });
    Ok((pages.collect(), false))
}

/// The bytes of a page, for someone who may see it.
pub async fn show(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    (path, studio, answer, page): (&str, &str, &str, &str),
) -> Result<(MediaKind, Vec<u8>), Failed> {
    let found = || {
        let studio = if path == ADDRESS {
            let studio = id::<Studio>(studio)?;
            allow(ask, &SHOW, &sees_who_comes(&studio))?;
            Some(studio)
        } else {
            allow(ask, &SHOW_MINE, &Need::SignedIn)?;
            None
        };
        let mut found = Err(DbFault::Unavailable.into());
        store.look(&mut |repos| {
            found = find(studio.as_ref(), (answer, page), repos, ask);
            Ok(())
        })?;
        found
    };
    let file = found().map_err(|stop| failed(stop, ask))?;
    let sealed = Sealed::new(files, ask, Purpose::FormPage);
    let stop = match sealed.get(&whole(&file.id)).await {
        Ok(Some(bytes)) => return Ok((file.kind, bytes)),
        // A restored copy can name a page whose bytes are gone.
        Ok(None) => ProblemCode::NotFound,
        Err(_) => ProblemCode::ServiceUnavailable,
    };
    Err(failed(stop.into(), ask))
}

fn find(
    studio: Option<&Id<Studio>>,
    (answer, page): (&str, &str),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<FileRow, Stop> {
    let row = signed(&id(answer)?, repos)?;
    let sees = match studio {
        Some(studio) => {
            setting(studio, repos, ask)?;
            sees(&row.answer.person, studio, repos, ask)?
        }
        None => sees_own(&row.answer, repos, ask)?,
    };
    if !is_for(&row.body, sees) {
        return Err(ProblemCode::NotFound.into());
    }
    let mut pages = repos.forms().pages(&row.answer.id)?.into_iter();
    let file = pages.find(|file| file.id.as_str() == page);
    Ok(file.ok_or(ProblemCode::NotFound)?)
}

/// What they signed on paper and nobody has scanned yet.
pub(crate) fn unscanned(
    person: &Id<Person>,
    now: Timestamp,
    repos: &dyn Repos,
) -> Result<Vec<FormToScan>, DbFault> {
    let rows = repos.forms().unscanned(person, now)?.into_iter();
    let forms = rows.map(|row| FormToScan {
        title: titles(&row.body),
        form_answer_id: row.answer.id,
        signed_at: row.answer.signed_at,
    });
    Ok(forms.collect())
}

impl Command for RemoveFormScan {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_form_scan",
        path: "/api/v1/people/forms/scan/remove",
        title: "Remove the scan of a form",
        description: "Deletes the pages of a form that was signed on paper. The form stays noted, and its scan is missing, or it was never signed, and the client is asked for it again. Only for managers.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            form_answer_id: Id::<FormAnswer>::example(1),
            never_signed: false,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(
            Permission::PeopleSensitive,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.forms().signed(&self.form_answer_id)?;
        let client = row.map(|row| row.answer.person);
        about::of_visitor(client.as_ref(), &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let row = signed(&self.form_answer_id, repos)?.answer;
        if sees(&row.person, &self.studio_id, repos, ask)? != Sees::Everything {
            return Err(ProblemCode::NotAllowed.into());
        }
        if !is_on_paper(&row) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let pages = repos.forms().pages(&row.id)?;
        if pages.is_empty() && !self.never_signed {
            return Ok(Done {});
        }
        for file in pages {
            delete(file, repos, ask)?;
        }
        let (person, form) = (row.person, row.form);
        let event = if self.never_signed {
            repos.forms().remove_answer(&row.id)?;
            DomainEvent::FormNotSigned { person, form }
        } else {
            repos.forms().remove_pages(&row.id)?;
            DomainEvent::FormScanRemoved { person, form }
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
