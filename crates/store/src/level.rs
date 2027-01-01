//! The books of an old copy, after something changed in it that has no entry there.

use jiff::Timestamp;
use openmind_core::books::{Check, SourceKind, after_restore};
use openmind_core::id::id_text;
use openmind_core::merchant::KeepsBooks;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::{EntryRow, Source};

use crate::repos::SqlRepos;

pub(crate) type Compared = (KeepsBooks, Vec<Check>);

/// Each makes its own entry, also at the same moment.
#[derive(Clone, Copy)]
pub(crate) enum Turn {
    /// Today's rows were put into an old copy.
    Carried,
    /// Who was erased before was erased in an old copy again.
    Erased,
}

/// What each merchant's books say next to the rest.
pub(crate) fn compare_books(tx: &impl Sql) -> Result<Vec<Compared>, DbFault> {
    let repos = SqlRepos(tx);
    let merchants = repos.books().merchants()?;
    let merchants = merchants
        .into_iter()
        .filter_map(|row| KeepsBooks::check(row.id, row.zone, row.state));
    merchants
        .map(|merchant| {
            let checks = repos.compare_accounts(merchant.id())?;
            Ok((merchant, checks))
        })
        .collect()
}

/// One entry for each merchant, for what came over without its other half.
pub(crate) fn level_books(
    tx: &impl Sql,
    before: &[Compared],
    (now, turn): (Timestamp, Turn),
) -> Result<(), DbFault> {
    let made = u64::try_from(now.as_millisecond()).map_err(|_| DbFault::TooLarge)?;
    let after = compare_books(tx)?;
    let first = match turn {
        Turn::Carried => 0,
        Turn::Erased => 1,
    };
    for (place, ((merchant, then), (_, checks))) in (0_u8..=u8::MAX).zip(before.iter().zip(&after))
    {
        let entry = after_restore(then, checks).map_err(|_| DbFault::TooLarge)?;
        if let Some(entry) = entry {
            let mut random = [place; 10];
            random[0] = first;
            let id = id_text("jrn", made, random);
            let row = EntryRow {
                id: id
                    .parse()
                    .map_err(|_| DbFault::Corrupt { column: "entry_id" })?,
                merchant: merchant.id().clone(),
                studio: None,
                on_day: merchant.zone().day(now),
                source: Source {
                    kind: SourceKind::Restore,
                    id,
                },
                revision: 1,
                reverses: None,
                entry,
            };
            SqlRepos(tx).books().write(&row, now)?;
        }
    }
    Ok(())
}
