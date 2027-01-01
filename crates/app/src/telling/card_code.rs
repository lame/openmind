//! The code with which a saved card pays one order on a website. The email says first what is paid,
//! because whoever asks for the code on a false page hopes that nobody reads that.

use jiff::Timestamp;
use openmind_contract::payment_box::Repeats;
use openmind_core::id::{Challenge, Id};
use openmind_core::keys::RootKey;
use openmind_core::locale::Locale;
use openmind_core::money::{Cents, Currency};
use openmind_core::order::{Fulfilment, OrderState};
use openmind_core::product::BillingInterval;
use openmind_core::sign_in::{self, Used};
use openmind_ports::database::DbFault;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::orders::{OrderRow, SoldLine};
use openmind_ports::repos::payment_box::CardCodeRow;

use super::dates::day_of_year;
use super::letters::Header;
use super::receipts::{place, price};
use super::visit::copy_in;
use crate::checkout::box_cards::minutes_until;
use crate::checkout::in_box::repeats;
use crate::words::Letter;

/// "every month", or "every 3 months".
fn how_often(every: BillingInterval, header: &Header<'_>) -> String {
    let ((one, more), (uno, varios), count) = match every {
        BillingInterval::Weeks(count) => (("week", "weeks"), ("cada semana", "semanas"), count),
        BillingInterval::Months(count) => (("month", "months"), ("cada mes", "meses"), count),
        BillingInterval::Years(count) => (("year", "years"), ("cada año", "años"), count),
    };
    if count.get() == 1 {
        header.say(&format!("every {one}"), uno)
    } else {
        header.say(
            &format!("every {count} {more}"),
            &format!("cada {count} {varios}"),
        )
    }
}

/// What is taken again, and that the card pays for all memberships.
fn again(later: &Repeats, currency: Currency, header: &Header<'_>) -> String {
    let amount = price(later.price, currency);
    let often = how_often(later.every, header);
    let from = day_of_year(later.next_on, header.locale);
    header.say(
        &format!("After that, {amount} is taken {often}, from {from}, until you end it. This card then pays for all your memberships there, also a bill that is still open."),
        &format!("Después se cobran {amount} {often}, desde el {from}, hasta que la termines. Esta tarjeta paga entonces todas tus membresías allí, también una cuenta que siga abierta."),
    )
}

struct Asked {
    digits: String,
    amount: String,
    what: String,
    site: String,
    minutes: u8,
    /// Credit that is spent as well.
    credit: Option<String>,
    again: Option<String>,
}

fn letter(asked: Asked, header: &Header<'_>) -> Letter {
    let seller = header.company;
    let Asked {
        digits,
        amount,
        what,
        site,
        minutes,
        credit,
        again,
    } = asked;
    let first = header.say(
        &format!("{digits} are the 8 digits to pay {amount} to {seller} for {what}, with your saved card."),
        &format!("{digits} son los 8 dígitos para pagar {amount} a {seller} por {what}, con tu tarjeta guardada."),
    );
    let credit = credit.map(|credit| {
        header.say(
            &format!("{credit} of your credit there is used as well."),
            &format!("También se usan {credit} de tu saldo allí."),
        )
    });
    let only = header.say(
        &format!("Type them only if you are buying this now, at {site}. They work for {minutes} minutes, once."),
        &format!("Escríbelos solo si estás comprando esto ahora, en {site}. Funcionan durante {minutes} minutos, una sola vez."),
    );
    let not_you = header.say(
        "If you are not buying this, do nothing, and nothing is taken. Never give the digits to anyone, not even to us.",
        "Si no estás comprando esto, no hagas nada y no se cobrará nada. Nunca le des los dígitos a nadie, ni siquiera a nosotros.",
    );
    let parts: Vec<_> = [Some(first), credit, again, Some(only), Some(not_you)]
        .into_iter()
        .flatten()
        .collect();
    Letter {
        subject: header.say(
            &format!("{digits} pays {amount} to {seller}"),
            &format!("{digits} paga {amount} a {seller}"),
        ),
        text: format!("{}\n", parts.join("\n\n")),
    }
}

fn names(lines: &[SoldLine], locale: &Locale, studio: &Locale) -> String {
    let lines = lines.iter();
    let bought = lines.filter(|one| one.line.gives != Fulfilment::SignUpFee);
    let names: Vec<_> = bought
        .filter_map(|one| {
            let name = copy_in(&one.name, locale, studio)?;
            Some(match one.line.quantity {
                1 => name.clone(),
                more => format!("{more} × {name}"),
            })
        })
        .collect();
    names.join(", ")
}

/// The code and what it pays, if it still can.
fn asked(
    challenge: &Id<Challenge>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<(CardCodeRow, OrderRow)>, DbFault> {
    let Some(row) = repos.payment_box().card_code(challenge)? else {
        return Ok(None);
    };
    let newest = repos.payment_box().newest_card_code(&row.order)?;
    let is_newest = newest.is_some_and(|newest| newest.id == row.id);
    let is_good = is_newest && row.facts.used == Used::No && row.facts.expires_at > now;
    let order = repos.orders().get(&row.order)?;
    let order = order.filter(|order| is_good && order.state == OrderState::AwaitingPayment);
    Ok(order.map(|order| (row, order)))
}

/// `None` if the code is over, or if there is nobody to write to.
pub(crate) fn message(
    repos: &dyn Repos,
    challenge: &Id<Challenge>,
    root: &RootKey,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Some((row, order)) = asked(challenge, repos, now)? else {
        return Ok(None);
    };
    let (mailbox, company) = (repos.people().mailbox(&row.person)?, repos.company().get()?);
    let Some((mailbox, company)) = mailbox.zip(company) else {
        return Ok(None);
    };
    let locale = mailbox.language.unwrap_or(company.default_locale);
    let Some((seller, studio, _)) = place(&order, &locale, now, repos)? else {
        return Ok(None);
    };
    let header = Header {
        given_name: "",
        company: &seller,
        locale: &locale,
        now,
        address: None,
    };
    let code = sign_in::card_code(root, challenge);
    let (first, last) = code.split_at_checked(4).unwrap_or((&code, ""));
    let credit = repos.payment_box().credit_in_box(&order.id)?;
    let credit = credit.unwrap_or(Cents::ZERO);
    let by_card = order.total.minus(credit);
    let later = repeats(&order, repos, now)?;
    let asked = Asked {
        digits: format!("{first} {last}"),
        amount: price(by_card.map_err(|_| DbFault::TooLarge)?, order.currency),
        what: names(&repos.orders().lines(&order.id)?, &locale, &studio),
        site: row.place.origin.as_str().replacen("https://", "", 1),
        minutes: minutes_until(row.facts.expires_at, now),
        credit: (credit > Cents::ZERO).then(|| price(credit, order.currency)),
        again: later.map(|later| again(&later, order.currency, &header)),
    };
    let letter = letter(asked, &header);
    Ok(Some(OutgoingMessage {
        to: mailbox.email,
        subject: letter.subject,
        text: letter.text,
        calendar: None,
    }))
}
