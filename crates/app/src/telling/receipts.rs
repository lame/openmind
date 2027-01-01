//! Receipts: what someone bought and how it was paid, and what went back to them.

use jiff::{SignedDuration, Timestamp};
use openmind_core::books::Tender;
use openmind_core::id::{Id, Order, Refund, Studio};
use openmind_core::locale::Locale;
use openmind_core::money::{Cents, Currency};
use openmind_core::order::{BackTo, Fulfilment, OrderState};
use openmind_core::payment::RefundState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::orders::{GivenBack, OrderRow, PaymentRow, SoldLine, SoldThrough};

use super::dates::day_of_year;
use super::letters::Header;
use super::sending::{Recipient, recipient};
use super::visit::{copy_in, full_name};
use crate::action::Ask;
use crate::words::Letter;

/// People want a receipt also when the email service was away for some days.
const HELPS_FOR: SignedDuration = SignedDuration::from_hours(7 * 24);

/// Sends the buyer a receipt, or tells them of a refund. Someone who did not say who they are gets
/// none.
pub(crate) fn plan(
    order: &OrderRow,
    refund: Option<&Id<Refund>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if order.buyer.is_none() || order.through == SoldThrough::Import {
        return Ok(());
    }
    let about = refund.map_or_else(|| order.id.as_str(), Id::as_str);
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: format!("receipt:{about}"),
        // Of its own, so that one that fails holds up no news about a visit.
        lane: format!("receipt:{}", order.id),
        effect: Effect::SendReceipt {
            order: order.id.clone(),
            refund: refund.cloned(),
        },
        merchant: Some(order.merchant.clone()),
        run_after: ask.now,
        give_up_at: after(ask.now, HELPS_FOR),
    };
    repos.effects().add(&effect, ask.now)
}

/// What stands on every receipt.
pub(super) struct Paper<'a> {
    order: &'a OrderRow,
    pub header: Header<'a>,
    /// Who sold it, as the studio is known and as the one who takes the money is.
    seller: String,
    day: String,
    /// Who bought it, if that is not who reads this.
    who: Option<String>,
    /// Someone else bought it, such as the child of who reads this.
    reads_for_other: bool,
}

impl Paper<'_> {
    /// To the order, or to all that they bought. What was sold at the desk has no page of its own, and
    /// whoever else reads for a child does not have it in their account.
    fn link(&self) -> Option<String> {
        let order = self.order;
        if self.reads_for_other {
            return None;
        }
        match order.through {
            SoldThrough::Web | SoldThrough::Billing => self.header.link(
                ("This purchase", "Esta compra"),
                &format!("/pay/{}", order.id),
            ),
            SoldThrough::Ios | SoldThrough::Android | SoldThrough::Desk | SoldThrough::Import => {
                self.header.link(("Your account", "Tu cuenta"), "/account")
            }
        }
    }

    pub fn price(&self, amount: Cents) -> String {
        price(amount, self.order.currency)
    }

    fn line(&self, (english, spanish): (&str, &str), amount: Cents) -> String {
        format!(
            "{}: {}",
            self.header.say(english, spanish),
            self.price(amount)
        )
    }

    fn number(&self) -> String {
        let number = self.header.say("Number", "Número");
        format!("{number} {}", self.order.number)
    }

    /// Whose purchase it is, from whom and when.
    pub fn head(&self) -> String {
        let who = self.who.as_ref();
        let who = who.map(|who| format!("{} {who}", self.header.say("For", "Para")));
        let day = format!("{}, {}", self.number(), self.day);
        let lines = who.into_iter().chain([self.seller.clone(), day]);
        lines.collect::<Vec<_>>().join("\n")
    }
}

pub(super) fn price(amount: Cents, currency: Currency) -> String {
    match currency.to_string().as_str() {
        "USD" => amount.to_dollars(),
        other => format!("{amount} {other}"),
    }
}

fn paid_with(tender: Tender) -> (&'static str, &'static str) {
    match tender {
        Tender::Card => ("Paid by card", "Pagado con tarjeta"),
        Tender::Bank => (
            "Paid from a bank account",
            "Pagado desde una cuenta bancaria",
        ),
        Tender::Cash => ("Paid in cash", "Pagado en efectivo"),
        Tender::Check => ("Paid by check", "Pagado con cheque"),
        Tender::GiftCard => ("Paid with a gift card", "Pagado con tarjeta de regalo"),
        Tender::Credit => ("Paid with your credit", "Pagado con tu crédito"),
        Tender::External => ("Paid in another way", "Pagado de otra forma"),
    }
}

/// "2 × Mat: $40.00", before any discount.
pub(super) fn sold(one: &SoldLine, paper: &Paper<'_>, studio: &Locale) -> Result<String, DbFault> {
    let line = &one.line;
    let name = copy_in(&one.name, paper.header.locale, studio);
    let name = name.map(String::as_str).unwrap_or_default();
    let name = match line.gives {
        Fulfilment::SignUpFee => paper.header.say(
            &format!("Joining {name}, once"),
            &format!("Inscripción en {name}, una sola vez"),
        ),
        Fulfilment::Pass
        | Fulfilment::Membership
        | Fulfilment::Course
        | Fulfilment::GiftCard
        | Fulfilment::Nothing => name.to_owned(),
    };
    let count = match line.quantity {
        1 => String::new(),
        more => format!("{more} × "),
    };
    let all = line.unit.times(line.quantity);
    let all = paper.price(all.map_err(|_| DbFault::TooLarge)?);
    Ok(format!("{count}{name}: {all}"))
}

/// What is taken off or added, the total, and tax that is already in it.
pub(super) fn sums(paper: &Paper<'_>) -> Result<Vec<String>, DbFault> {
    let order = paper.order;
    let without_tax = order.subtotal.minus(order.discount);
    let without_tax = without_tax.and_then(|sum| sum.plus(order.tip));
    let is_within = without_tax.map_err(|_| DbFault::TooLarge)? == order.total;
    let on_top = if is_within { Cents::ZERO } else { order.tax };
    let within = if is_within { order.tax } else { Cents::ZERO };
    let changes = [
        (("Discount", "Descuento"), order.discount.negated()),
        (("Tax", "Impuestos"), on_top),
        (("Tip", "Propina"), order.tip),
    ];
    let changes = changes.into_iter().filter(|(_, amount)| !amount.is_zero());
    let mut lines: Vec<_> = changes
        .map(|(name, amount)| paper.line(name, amount))
        .collect();
    lines.push(paper.line(("Total", "Total"), order.total));
    if !within.is_zero() {
        lines.push(paper.line(("Tax in it", "Impuestos incluidos"), within));
    }
    Ok(lines)
}

fn receipt(
    paper: &Paper<'_>,
    lines: &[SoldLine],
    payments: &[PaymentRow],
    studio: &Locale,
) -> Result<Letter, DbFault> {
    let header = &paper.header;
    let title = header.say("Your receipt", "Tu recibo");
    let lines = lines.iter().map(|line| sold(line, paper, studio));
    let lines: Vec<_> = lines.collect::<Result<_, _>>()?;
    let payments = payments.iter();
    let payments: Vec<_> = payments
        .map(|one| paper.line(paid_with(one.tender), one.amount))
        .collect();
    let where_to_look = header.say(
        "You find everything you bought in your account.",
        "En tu cuenta encuentras todo lo que compraste.",
    );
    let where_to_look = [Some(where_to_look), paper.link()].into_iter().flatten();
    let parts = [
        format!("{title}\n{}", paper.head()),
        lines.join("\n"),
        sums(paper)?.join("\n"),
        payments.join("\n"),
        where_to_look.collect::<Vec<_>>().join("\n"),
    ];
    let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    let number = header.say("number", "número");
    let number = format!("{number} {}", paper.order.number);
    let subject = format!("{}: {title}, {number}", header.company);
    Ok(header.letter(subject, &parts))
}

/// Where the money went.
fn arrives(back: &GivenBack, tender: Tender, header: &Header<'_>) -> String {
    match back.back_to.tender(tender) {
        Tender::Card | Tender::Bank => header.say(
            "It is on its way to the card you paid with. Banks may take up to ten working days to show it.",
            "Va en camino a la tarjeta con la que pagaste. Los bancos pueden tardar hasta diez días hábiles en mostrarlo.",
        ),
        Tender::Credit | Tender::GiftCard => header.say(
            "It is credit now, for whatever is bought next.",
            "Ahora es crédito para la próxima compra.",
        ),
        Tender::Cash => header.say("You got it in cash.", "Lo recibiste en efectivo."),
        Tender::Check | Tender::External => header.say(
            "You get it back in the way you paid.",
            "Lo recibes de vuelta de la misma forma en que pagaste.",
        ),
    }
}

fn given_back(paper: &Paper<'_>, back: &GivenBack, tender: Tender) -> Letter {
    let header = &paper.header;
    let amount = paper.price(back.amount);
    let title = match back.back_to {
        BackTo::Credit => header.say("You have new credit", "Tienes crédito nuevo"),
        BackTo::Original | BackTo::Cash => header.say("We paid you back", "Te devolvimos dinero"),
    };
    let of = header.say("Of your purchase:", "De tu compra:");
    let parts = [
        Some(format!("{title}: {amount}")),
        Some(format!("{of}\n{}", paper.head())),
        Some(arrives(back, tender, header)),
        paper.link(),
    ];
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    header.letter(format!("{}: {title}, {amount}", header.company), &parts)
}

/// The name of the studio, its language and the day there.
pub(super) fn place(
    order: &OrderRow,
    locale: &Locale,
    at: Timestamp,
    repos: &dyn Repos,
) -> Result<Option<(String, Locale, String)>, DbFault> {
    let is_here = |id: &Id<Studio>| *id == order.studio;
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|one| is_here(&one.id));
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|one| one.id == order.merchant);
    Ok(studio.zip(merchant).map(|(studio, merchant)| {
        let mut names = vec![studio.name];
        if !names.contains(&merchant.name) {
            names.push(merchant.name);
        }
        let day = day_of_year(studio.time_zone.day(at), locale);
        (names.join(", "), studio.locale, day)
    }))
}

/// What is on top of the paper, for who reads it. `at` is the day it is about.
pub(super) fn open<'a>(
    order: &'a OrderRow,
    reader: &'a Recipient,
    at: Timestamp,
    now: Timestamp,
    repos: &dyn Repos,
) -> Result<Option<(Paper<'a>, Locale)>, DbFault> {
    let Some((seller, studio, day)) = place(order, &reader.locale, at, repos)? else {
        return Ok(None);
    };
    let whose = if order.through == SoldThrough::Billing {
        repos.orders().lines(&order.id)?.pop()
    } else {
        None
    };
    let whose = whose.and_then(|line| line.line.for_person);
    let whose = whose.or_else(|| order.buyer.clone());
    let who = match whose.filter(|person| *person != reader.person) {
        Some(person) => repos.people().name(&person)?,
        None => None,
    };
    let paper = Paper {
        order,
        header: reader.header(now),
        seller,
        day,
        reads_for_other: order.buyer.as_ref() != Some(&reader.person),
        who: who.map(|name| full_name(&name, &reader.locale)),
    };
    Ok(Some((paper, studio)))
}

/// The email. `None` if there is nobody to write to, or if it is not so any more.
pub(crate) fn letter(
    repos: &dyn Repos,
    order: &Id<Order>,
    refund: Option<&Id<Refund>>,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Some(order) = repos.orders().get(order)? else {
        return Ok(None);
    };
    let is_sold = !matches!(
        order.state,
        OrderState::Open | OrderState::AwaitingPayment | OrderState::Void
    );
    let paid_at = order.paid_at.filter(|_| is_sold);
    let Some((buyer, at)) = order.buyer.as_ref().zip(paid_at) else {
        return Ok(None);
    };
    let Some(reader) = recipient(buyer, repos)? else {
        return Ok(None);
    };
    let Some((paper, studio)) = open(&order, &reader, at, now, repos)? else {
        return Ok(None);
    };
    let payments = repos.orders().payments(&order.id)?;
    let letter = match refund {
        None => {
            let lines = repos.orders().lines(&order.id)?;
            Some(receipt(&paper, &lines, &payments, &studio)?)
        }
        Some(refund) => {
            let mut all = repos.orders().refunds(&order.id)?.into_iter();
            let back = all.find(|one| one.id == *refund);
            let back = back.filter(|one| one.state == RefundState::Succeeded);
            back.and_then(|back| {
                let payment = payments.iter().find(|one| one.id == back.payment)?;
                Some(given_back(&paper, &back, payment.tender))
            })
        }
    };
    Ok(letter.map(|letter| reader.message(letter, None)))
}
