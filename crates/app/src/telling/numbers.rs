//! The numbers of the last week or month. Totals only: an email can be read by others, so it names no
//! client.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_contract::reports::{AttendanceReport, RetentionSum, SalesReport, SalesSum};
use openmind_core::access::{Actor, Permission, Strength};
use openmind_core::id::{Id, Person};
use openmind_core::money::{Cents, Currency};
use openmind_core::report::{Days, Every, percent};
use openmind_ports::database::DbFault;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::report_emails::ReportEmailRow;

use super::dates::day_of_year;
use super::letters::Header;
use super::receipts::price;
use super::sending::recipient;
use crate::action::Stop;
use crate::jobs::fault;
use crate::pieces::Pieces;
use crate::reports::attendance::HowMany;
use crate::reports::questions::ask;
use crate::reports::retention::Sums;
use crate::reports::sales::{self, WhatSold};
use crate::reports::{Reader, Wanted};
use crate::sign_in::recovery;

/// What this person may see of these days, now that it is sent. `None` if that is nothing.
struct Numbers {
    attendance: AttendanceReport,
    retention: [RetentionSum; 2],
    sales: Option<Money>,
}

enum Money {
    Sums {
        report: Box<SalesReport>,
        currency: Currency,
        /// They may see reports in more studios than they may see money in.
        is_of_fewer: bool,
    },
    TwoCurrencies,
}

impl Money {
    fn read(
        wanted: Wanted,
        visits: &Wanted,
        repos: &dyn Repos,
        pieces: Option<&Pieces>,
    ) -> Result<Self, DbFault> {
        let currency = match sales::currency(&wanted, repos) {
            Err(Stop::Refused(why)) if why.code == ProblemCode::TwoCurrencies => {
                return Ok(Self::TwoCurrencies);
            }
            currency => currency.map_err(fault)?,
        };
        let is_of_fewer = wanted.has_fewer_studios_than(visits);
        let report = ask(&WhatSold { wanted, currency }, repos, pieces)?;
        let currency = report.currency.parse();
        Ok(Self::Sums {
            currency: currency.map_err(|_| DbFault::Corrupt { column: "currency" })?,
            report: Box::new(report),
            is_of_fewer,
        })
    }
}

/// Nothing for what they may not see any more.
fn allowed<T>(answer: Result<T, Stop>) -> Result<Option<T>, DbFault> {
    match answer {
        Ok(answer) => Ok(Some(answer)),
        Err(Stop::Refused(_)) => Ok(None),
        Err(stop) => Err(fault(stop)),
    }
}

impl Numbers {
    fn read(
        row: &ReportEmailRow,
        days: Days,
        repos: &dyn Repos,
        reader: Reader<'_>,
        pieces: Option<&Pieces>,
    ) -> Result<Option<Self>, DbFault> {
        let wanted = |needed: &[Permission]| {
            let days = (days.from(), days.until());
            Wanted::read(row.studio.as_ref(), days, needed, repos, reader)
        };
        let Some(visits) = allowed(wanted(&[Permission::ReportsView]))? else {
            return Ok(None);
        };
        let money = allowed(wanted(&sales::NEEDED))?;
        let sales = money.map(|money| Money::read(money, &visits, repos, pieces));
        let sales = sales.transpose()?;
        let wanted = visits;
        let attendance = HowMany {
            wanted: wanted.clone(),
        };
        Ok(Some(Self {
            attendance: ask(&attendance, repos, pieces)?,
            retention: ask(&Sums { wanted }, repos, pieces)?,
            sales,
        }))
    }
}

/// "Visits to classes: 120 (before: 98)".
fn line(name: &str, now: &str, before: &str, header: &Header<'_>) -> String {
    let earlier = header.say("before", "antes");
    format!("{name}: {now} ({earlier}: {before})")
}

fn of_hundred(part: Option<u32>, header: &Header<'_>) -> String {
    part.map_or_else(|| header.say("none", "nada"), |part| format!("{part}%"))
}

fn visits(report: &AttendanceReport, header: &Header<'_>) -> String {
    let (now, then) = (&report.total, &report.before.sum);
    let count = |english, spanish, now: u32, before: u32| {
        let name = header.say(english, spanish);
        line(&name, &now.to_string(), &before.to_string(), header)
    };
    let (is, was) = (&now.counts, &then.counts);
    let lines = [
        header.say("Attendance", "Asistencia"),
        count("Classes held", "Clases dadas", is.classes, was.classes),
        count(
            "Visits to classes",
            "Visitas a clases",
            is.class_visits,
            was.class_visits,
        ),
        line(
            &header.say("Places used", "Lugares ocupados"),
            &of_hundred(now.filled_percent, header),
            &of_hundred(then.filled_percent, header),
            header,
        ),
        count(
            "Visits to private sessions",
            "Visitas a sesiones privadas",
            is.private_visits,
            was.private_visits,
        ),
        count("No-shows", "Ausencias", is.no_shows, was.no_shows),
        count(
            "Late cancels",
            "Cancelaciones tardías",
            is.late_cancels,
            was.late_cancels,
        ),
    ];
    lines.join("\n")
}

fn stay([now, then]: &[RetentionSum; 2], header: &Header<'_>) -> String {
    let count = |english, spanish, now: u32, before: u32| {
        let name = header.say(english, spanish);
        line(&name, &now.to_string(), &before.to_string(), header)
    };
    // Those of these days have had little time to come back. Most of those before have.
    let earlier = then.first_visits.counts;
    let back = percent(earlier.came_back, earlier.new_clients);
    let new = now.first_visits.counts.new_clients;
    let mut lines = vec![
        header.say("Clients who stay", "Clientes que se quedan"),
        count("New clients", "Clientes nuevos", new, earlier.new_clients),
        count(
            "Members who joined",
            "Miembros nuevos",
            now.members_joined,
            then.members_joined,
        ),
        count(
            "Members who left",
            "Miembros que se fueron",
            now.members_left,
            then.members_left,
        ),
        count(
            "Members at the end",
            "Miembros al final",
            now.members_at_end,
            then.members_at_end,
        ),
    ];
    lines.extend(back.map(|back| {
        let name = header.say(
            "Of the new clients of the days before, have come back",
            "De los clientes nuevos de los días anteriores, ya volvieron",
        );
        format!("{name}: {back}%")
    }));
    lines.join("\n")
}

fn money(money: &Money, header: &Header<'_>) -> String {
    let title = header.say(
        "Sales, without tax and tips",
        "Ventas, sin impuestos ni propinas",
    );
    let Money::Sums {
        report,
        currency,
        is_of_fewer,
    } = money
    else {
        let why = header.say(
            "Your studios have different currencies, so there is no sum. Choose one studio for this email under Reports.",
            "Tus estudios tienen monedas distintas, así que no hay una suma. Elige un estudio para este correo en Informes.",
        );
        return format!("{title}\n{why}");
    };
    let (now, then) = (&report.total, &report.before.sum);
    let amount = |english, spanish, of: fn(&SalesSum) -> Cents| {
        let name = header.say(english, spanish);
        let [now, then] = [now, then].map(|sum| price(of(sum), *currency));
        line(&name, &now, &then, header)
    };
    let mut lines = vec![
        title,
        amount("Sold", "Vendido", |sum| sum.sold),
        amount("Paid back", "Devuelto", |sum| sum.refunded),
        amount("Gift cards sold", "Tarjetas de regalo vendidas", |sum| {
            sum.gift_cards
        }),
        amount(
            "What the visits were worth",
            "Valor de las visitas",
            |sum| sum.visits_worth,
        ),
    ];
    if *is_of_fewer {
        lines.push(header.say(
            "Only of the studios whose money you may see.",
            "Solo de los estudios cuyo dinero puedes ver.",
        ));
    }
    lines.join("\n")
}

fn of_studio(row: &ReportEmailRow, repos: &dyn Repos) -> Result<Option<String>, DbFault> {
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|one| Some(&one.id) == row.studio.as_ref());
    Ok(studio.map(|studio| studio.name))
}

/// The email about the days that end on `until`. `None` if they stopped it, or may not see it.
pub(crate) fn letter(
    repos: &dyn Repos,
    person: &Id<Person>,
    until: Date,
    (now, pieces): (Timestamp, Option<&Pieces>),
) -> Result<Option<OutgoingMessage>, DbFault> {
    let row = repos.report_emails().of(person)?;
    let next = until.tomorrow().ok();
    let days = row.as_ref().zip(next);
    let days = days.and_then(|(row, next)| row.every.last(next));
    // Whoever changed from weeks to months in between waits for the month.
    let Some((row, days)) = row.zip(days.filter(|days| days.until() == until)) else {
        return Ok(None);
    };
    let roles = recovery::roles_in_use(person, repos)?;
    let actor = Actor::Person {
        id: person.clone(),
        roles,
        held_back: Vec::new(),
        strength: Strength::Usual,
    };
    let reader = Reader { actor: &actor, now };
    let Some(numbers) = Numbers::read(&row, days, repos, reader, pieces)? else {
        return Ok(None);
    };
    let to = recipient(person, repos)?.filter(|to| to.person == *person);
    let Some(to) = to else {
        return Ok(None);
    };
    let header = to.header(now);
    let title = match row.every {
        Every::Week => header.say("Your week in numbers", "Tu semana en números"),
        Every::Month => header.say("Your month in numbers", "Tu mes en números"),
    };
    let [from, until] = [days.from(), days.until()].map(|day| day_of_year(day, &to.locale));
    let mut head = vec![title.clone()];
    head.extend(of_studio(&row, repos)?);
    head.push(header.say(
        &format!("{from} to {until}"),
        &format!("Del {from} al {until}"),
    ));
    let mut parts = vec![
        head.join("\n"),
        visits(&numbers.attendance, &header),
        stay(&numbers.retention, &header),
    ];
    parts.extend(numbers.sales.map(|sales| money(&sales, &header)));
    parts.push(header.say(
        "What each number means and what is behind it stands under Reports. You can stop this email there too.",
        "En Informes ves qué significa cada número y qué hay detrás. Ahí también puedes dejar de recibir este correo.",
    ));
    let letter = header.letter(format!("{}: {title}", to.company), &parts);
    Ok(Some(to.message(letter, None)))
}
