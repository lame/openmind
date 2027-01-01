//! A studio takes everything along: files that another Openmind reads, and every table there is.
//! What a person asks for is read page by page, so nothing is prepared and nothing is left behind.

use openmind_contract::exports::{
    ExportInfo, ExportLines, ExportRows, ExportStarted, Exports, ListExports, ReadAllTables,
    ReadExport, StartExport,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::export::{Column, SENSITIVE_MARK, column, has_table, is_open, is_sensitive};
use openmind_core::gift_card::on_the_card;
use openmind_core::id::{Export, Id, Kind, Merchant};
use openmind_core::import::ImportPart;
use openmind_core::import::columns::Field;
use openmind_core::import::write::{cells, fields};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::money::Cents;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::repos::exports::{Era, ExportNote, ExportedRow, RowsWanted, Shape, WholeRows};
use openmind_ports::repos::{DomainEvent, Repos};
use serde_json::{Map, Value};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::books::merchant_or_first;
use crate::pieces::at_once;

/// What a row of a list costs, in what [`at_once`] counts. A client is read with all their visits.
const ONE_ROW: u32 = 4;
const LINES_AT_ONCE: u16 = 500;
const SHOWN: u32 = 10;
const LOOKED_AT: u32 = 100;

/// Whoever takes everything along sees everyone in the company.
fn takes_all() -> Need {
    Need::Strong(Box::new(Need::Can(Permission::CompanyEdit, Scope::Company)))
}

fn check_open(id: &Id<Export>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let mut notes = repos.exports().notes(LOOKED_AT)?.into_iter();
    let is_theirs =
        |note: &ExportNote| note.id == *id && ask.person().is_ok_and(|it| note.by == *it);
    match notes.find(is_theirs) {
        Some(note) if is_open(note.at, ask.now) => Ok(()),
        Some(_) | None => Err(ProblemCode::NotFound.into()),
    }
}

impl Command for StartExport {
    type Done = ExportStarted;
    const FACTS: Facts = Facts {
        name: "start_export",
        path: "/api/v1/exports/start",
        title: "Take everything along",
        description: "Lets the one who asks read everything that the studio keeps here for a day: clients, passes, memberships, bookings, visits and sales as another Openmind reads them, and every table. Every owner sees that they did.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        takes_all()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ExportStarted, Stop> {
        let note = ExportNote {
            id: ask.new_id()?,
            by: ask.person()?.clone(),
            at: ask.now,
        };
        repos.exports().note(&note)?;
        let event = DomainEvent::ExportStarted {
            export: note.id.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(ExportStarted { export_id: note.id })
    }
}

impl Query for ListExports {
    type Answer = Exports;
    const FACTS: Facts = Facts {
        name: "list_exports",
        path: "/api/v1/exports",
        title: "Who took everything along",
        description: "The last times that someone took everything along, the newest first.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::CompanyEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Exports, Stop> {
        let mut items = Vec::new();
        for note in repos.exports().notes(SHOWN)? {
            let person = repos.directory().get(&note.by)?;
            let name = person.map(|it| it.details.name);
            let name = name.map(|name| format!("{} {}", name.given, name.family));
            items.push(ExportInfo {
                export_id: note.id,
                by_name: name.unwrap_or_default().trim().to_owned(),
                at: note.at,
            });
        }
        Ok(Exports { items })
    }
}

/// Where a reader of several lists is: which one, and after which row.
fn place<'a>(after: Option<&'a str>, first: &'a str) -> Result<(&'a str, &'a str), Stop> {
    match after {
        None => Ok((first, "")),
        Some(after) => Ok(after.split_once(' ').ok_or(ProblemCode::NotFound)?),
    }
}

fn day_field(part: ImportPart) -> Field {
    if part == ImportPart::Passes {
        Field::BoughtOn
    } else {
        Field::Day
    }
}

/// What nobody can use, because the money for it went back. A list says what is good, so it stays out,
/// and the tables have it. Of credit, the rest goes along. Passes are left out where they are read.
fn stands_still(
    part: ImportPart,
    row: &mut ExportedRow,
    seller: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    if part == ImportPart::GiftCards {
        return repos.gift_cards().is_stopped(&key_of(row)?);
    }
    if part != ImportPart::Credit {
        return Ok(false);
    }
    let left = repos.credit().left(&key_of(row)?, seller)?;
    row.record.set(Field::Amount, left.get().to_string());
    Ok(left <= Cents::ZERO)
}

fn key_of<K: Kind>(row: &ExportedRow) -> Result<Id<K>, DbFault> {
    row.key
        .parse()
        .map_err(|_| DbFault::Corrupt { column: "key" })
}

/// As a file says it: the day where it was bought, and the code that opens a gift card.
fn written(
    part: ImportPart,
    row: ExportedRow,
    zone: &Zone,
    root: &RootKey,
) -> Result<Vec<String>, DbFault> {
    let mut record = row.record;
    if let Some(at) = row.at {
        record.set(day_field(part), zone.day(at).to_string());
    }
    if let Some(sealed) = record.take(Field::GiftCode) {
        let code = opened(root, Purpose::GiftCard, &row.key, &sealed)?;
        record.set(Field::GiftCode, code);
    }
    Ok(cells(part, &record))
}

fn opened(root: &RootKey, purpose: Purpose, of: &str, sealed: &str) -> Result<String, DbFault> {
    let plain = root.open(purpose, of, sealed);
    let plain = plain.map_err(|_| DbFault::Corrupt { column: "sealed" })?;
    // Only a gift card can have a code that is kept in another way than it is typed.
    let plain = plain.reveal();
    let plain = if purpose == Purpose::GiftCard {
        on_the_card(plain)
    } else {
        plain
    };
    Ok(plain.to_owned())
}

impl Query for ReadExport {
    type Answer = ExportRows;
    const FACTS: Facts = Facts {
        name: "read_export",
        path: "/api/v1/exports/rows",
        title: "One list to take along",
        description: "Some rows about one thing, with the columns that an import reads. Ask again with `next` until it is missing.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            export_id: Id::example(1),
            merchant_id: None,
            part: ImportPart::People,
            after: None,
        }
    }

    fn needs(&self) -> Need {
        takes_all()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ExportRows, Stop> {
        check_open(&self.export_id, repos, ask)?;
        let seller = merchant_or_first(repos, self.merchant_id.as_ref())?;
        let most = at_once(ask.pieces) / ONE_ROW;
        let (era_word, after) = place(self.after.as_deref(), "here")?;
        let era = if era_word == "here" {
            Era::Here
        } else {
            Era::Before
        };
        let found = repos.exports().rows(&RowsWanted {
            part: self.part,
            era,
            merchant: &seller.id,
            today: seller.zone.day(ask.now),
            after,
            most,
        })?;
        let is_full = u32::try_from(found.len()).is_ok_and(|rows| rows >= most);
        let next = match found.last() {
            Some(last) if is_full => Some(format!("{era_word} {}", last.key)),
            Some(_) | None if era == Era::Here && self.part.is_history() => {
                Some("before ".to_owned())
            }
            Some(_) | None => None,
        };
        let root = &ask.secrets.root;
        let mut rows = Vec::new();
        for mut row in found {
            let is_here = era == Era::Here;
            if !is_here || !stands_still(self.part, &mut row, &seller.id, repos)? {
                rows.push(written(self.part, row, &seller.zone, root)?);
            }
        }
        Ok(ExportRows {
            headers: fields(self.part).collect(),
            rows,
            next,
        })
    }
}

/// One row by the names of its columns, without what stays here. `None` if all of it does.
fn line(
    shape: &Shape,
    values: Vec<Value>,
    root: &RootKey,
    with_sensitive: bool,
) -> Result<Option<String>, DbFault> {
    let all: Map<String, Value> = shape.columns.iter().cloned().zip(values).collect();
    let is_marked = all.get(SENSITIVE_MARK).and_then(Value::as_i64) == Some(1);
    if is_marked && !with_sensitive {
        return Ok(None);
    }
    let mut shown = Map::new();
    for (name, value) in &all {
        match column(&shape.name, name) {
            Column::LeftOut => {}
            sealed if is_sensitive(sealed) && !with_sensitive => {}
            Column::Shown => {
                shown.insert(name.clone(), value.clone());
            }
            Column::Opened { purpose, of } => {
                let of = all.get(of).and_then(Value::as_str).unwrap_or_default();
                let plain = value.as_str();
                let plain = plain.map(|sealed| opened(root, purpose, of, sealed));
                let name = name.trim_end_matches("_sealed").to_owned();
                shown.insert(name, plain.transpose()?.into());
            }
        }
    }
    let line = serde_json::json!({ "table": shape.name, "row": shown });
    Ok(Some(line.to_string()))
}

impl Query for ReadAllTables {
    type Answer = ExportLines;
    const FACTS: Facts = Facts {
        name: "read_all_tables",
        path: "/api/v1/exports/tables",
        title: "Every table to take along",
        description: "Some rows of every table, one after the other, without what only opens doors, such as passwords and keys. Ask again with `next` until it is missing.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            export_id: Id::example(1),
            with_sensitive: false,
            after: None,
        }
    }

    fn needs(&self) -> Need {
        takes_all()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ExportLines, Stop> {
        check_open(&self.export_id, repos, ask)?;
        let (from, after) = place(self.after.as_deref(), "")?;
        let shapes = repos.exports().shapes()?.into_iter();
        let shapes = shapes
            .filter(|shape| has_table(&shape.name))
            .skip_while(|shape| shape.name.as_str() < from);
        // An empty table costs nothing, so the answer goes on to the first that has rows.
        for shape in shapes {
            let after = Some(after).filter(|after| !after.is_empty() && shape.name == from);
            let page = repos.exports().page(&shape.name, after, LINES_AT_ONCE)?;
            let Some(WholeRows { rows, last }) = page else {
                continue;
            };
            let root = &ask.secrets.root;
            let lines = rows
                .into_iter()
                .filter_map(|row| line(&shape, row, root, self.with_sensitive).transpose());
            return Ok(ExportLines {
                lines: lines.collect::<Result<_, _>>()?,
                next: Some(format!("{} {last}", shape.name)),
            });
        }
        Ok(ExportLines {
            lines: Vec::new(),
            next: None,
        })
    }
}
