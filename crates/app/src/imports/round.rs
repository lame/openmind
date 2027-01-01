//! What each step of an import needs to know, and how one row finds the others that it names.

use std::cell::RefCell;
use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_core::id::{Id, Kind, Person};
use openmind_core::import::columns::Field;
use openmind_core::import::plan::Soon;
use openmind_core::import::record::Record;
use openmind_core::import::{ImportPart, NameKind, Trouble, TroubleKind, Verdict};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::imports::{ImportRow, Outside, StagedRow};
use openmind_ports::repos::places::StudioRow;

use super::names::Names;
use crate::action::{Ask, Stop};
use crate::books::merchant;
use crate::jobs::fault;

/// Why a row does not simply come over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Not {
    Because(Trouble),
    /// Nothing is wrong with it.
    Now(Verdict),
    Db(DbFault),
}

impl From<DbFault> for Not {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<Trouble> for Not {
    fn from(trouble: Trouble) -> Self {
        Self::Because(trouble)
    }
}

pub(super) type Looked<T> = Result<T, Not>;

/// A refusal of ours means that the row does not fit with what is here.
pub(super) fn conflict(field: Field) -> impl FnOnce(Stop) -> Not {
    move |stop| match stop {
        Stop::Db(DbFault::Constraint(_)) | Stop::Refused(_) | Stop::RefusedAndNoted(_) => {
            Trouble::of(TroubleKind::Conflict, field).into()
        }
        Stop::Db(fault) => fault.into(),
    }
}

/// One of ours that a row stands for.
pub(super) fn ours<K: Kind>(id: Option<&str>) -> Result<Id<K>, DbFault> {
    let column = "our_id";
    let id = id.and_then(|id| id.parse().ok());
    id.ok_or(DbFault::Corrupt { column })
}

/// Something that was there a moment ago is not.
pub(super) fn not_there() -> DbFault {
    DbFault::Corrupt { column: "our_id" }
}

pub(super) struct Round<'a> {
    pub import: &'a ImportRow,
    pub studio: StudioRow,
    /// Of the merchant.
    pub today: Date,
    pub names: Names,
    pub seller: MerchantRow,
    pub repos: &'a dyn Repos,
    pub ask: &'a Ask<'a>,
    /// Every mark of a person who was erased, by the mark.
    pub erased: RefCell<BTreeMap<String, Id<Person>>>,
}

impl<'a> Round<'a> {
    /// The quick reading of this round, if one runs now.
    pub fn soon(&self) -> Option<&Soon> {
        let fetched = self.import.fetched.as_ref()?;
        let soon = fetched.soon.as_ref()?;
        (soon.round == self.import.round && !soon.is_over).then_some(soon)
    }

    pub fn new(
        import: &'a ImportRow,
        repos: &'a dyn Repos,
        ask: &'a Ask<'a>,
    ) -> Result<Self, DbFault> {
        let mut studios = repos.places().studios()?.into_iter();
        let studio = studios.find(|studio| studio.id == import.studio);
        let column = "studio_id";
        let seller = merchant(repos, Some(&import.merchant)).map_err(fault)?;
        Ok(Self {
            import,
            studio: studio.ok_or(DbFault::Corrupt { column })?,
            today: seller.zone.day(ask.now),
            names: Names(repos.imports().names(&import.id)?),
            seller,
            repos,
            ask,
            erased: RefCell::new(repos.erasing().marks()?),
        })
    }

    /// The one row that has this id or, if none has, this other name.
    pub fn row(
        &self,
        part: ImportPart,
        (id, other): (Option<&str>, Option<&str>),
        field: Field,
    ) -> Looked<StagedRow> {
        let imports = self.repos.imports();
        let mut found = Vec::new();
        for name in [id.map(Outside::Id), other.map(Outside::OtherName)] {
            if let (true, Some(name)) = (found.is_empty(), name) {
                found = imports.find(&self.import.id, part, name)?;
            }
        }
        if found.len() > 1 {
            return Err(Trouble::of(TroubleKind::Conflict, field).into());
        }
        let found = found.into_iter().next();
        Ok(found.ok_or(Trouble::unknown(field))?)
    }

    /// The client that a row is about.
    pub fn client(&self, row: &StagedRow) -> Looked<StagedRow> {
        let who = row.who.as_deref();
        let client = self.row(ImportPart::People, (who, who), Field::PersonId)?;
        match client.verdict {
            Verdict::Problem | Verdict::LeftOut => Err(Trouble::unknown(Field::PersonId).into()),
            Verdict::Unchecked
            | Verdict::Create
            | Verdict::Link
            | Verdict::Update
            | Verdict::Same
            | Verdict::Gone
            | Verdict::Over => Ok(client),
        }
    }

    /// The client, who is here by now.
    pub fn person(&self, row: &StagedRow) -> Looked<Id<Person>> {
        let client = self.client(row)?;
        let id = client.our_id.as_deref().and_then(|id| id.parse().ok());
        Ok(id.ok_or(Trouble::unknown(Field::PersonId))?)
    }

    pub fn class_row(&self, record: &Record) -> Looked<StagedRow> {
        let key = record.class_key();
        let names = (record.text(Field::SessionId), key.as_deref());
        self.row(ImportPart::Sessions, names, Field::SessionId)
    }

    /// The class that a booking is for.
    pub fn class(&self, record: &Record) -> Looked<StagedRow> {
        let class = self.class_row(record)?;
        match class.verdict {
            Verdict::Problem | Verdict::Gone => Err(Trouble::unknown(Field::SessionId).into()),
            not @ (Verdict::LeftOut | Verdict::Over) => Err(Not::Now(not)),
            Verdict::Unchecked
            | Verdict::Create
            | Verdict::Link
            | Verdict::Update
            | Verdict::Same => Ok(class),
        }
    }

    /// The one of ours that a person said a name stands for. `None`: the row has no such name, or
    /// comes over without it.
    pub fn named<K: Kind>(
        &self,
        record: &Record,
        (kind, field): (NameKind, Field),
    ) -> Looked<Option<Id<K>>> {
        let Some(name) = record.text(field) else {
            return Ok(None);
        };
        let id = self
            .names
            .get(kind, name)
            .and_then(|row| row.our_id.clone());
        id.map(|id| id.parse()).transpose().map_err(|_| {
            let column = "our_id";
            DbFault::Corrupt { column }.into()
        })
    }
}
