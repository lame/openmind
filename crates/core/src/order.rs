//! Orders: what each line costs with discount and tax, how an order moves on, and how a refund is
//! split.

use std::fmt;
use std::num::NonZeroU32;

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::books::{RefundParts, SoldAs, Tender};
use crate::money::{AmountError, Cents};
use crate::product::ProductKind;
use crate::split::{Bps, Rounding};

/// How prices are shown. It is one choice for each merchant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaxMode {
    None,
    /// Tax is added to the price.
    Exclusive,
    /// Tax is in the price.
    Inclusive,
}

/// Millionths, because some rates are finer than a hundredth of a percent: 8.875% is 88,750.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaxRate(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotATaxRate;

impl TaxRate {
    pub const NONE: Self = Self(0);
    const WHOLE: u32 = 1_000_000;

    pub fn new(millionths: u32) -> Result<Self, NotATaxRate> {
        (millionths <= Self::WHOLE)
            .then_some(Self(millionths))
            .ok_or(NotATaxRate)
    }

    pub fn get(self) -> u32 {
        self.0
    }

    /// The tax of an amount, rounded half up.
    fn of(self, amount: Cents, mode: TaxMode) -> Cents {
        let whole = match mode {
            TaxMode::None => return Cents::ZERO,
            TaxMode::Exclusive => Self::WHOLE,
            TaxMode::Inclusive => Self::WHOLE.saturating_add(self.0),
        };
        if self.0 == 0 {
            return Cents::ZERO;
        }
        amount.portion(u64::from(self.0), u64::from(whole))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineAsk {
    pub sold: SoldAs,
    pub unit: Cents,
    pub quantity: NonZeroU32,
    pub tax: TaxRate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discount {
    Percent(Bps),
    /// Never more than the goods it applies to.
    Amount(Cents),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderAsk {
    pub lines: Vec<LineAsk>,
    pub discount: Option<Discount>,
    pub tax: TaxMode,
    pub tip: Cents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedLine {
    pub sold: SoldAs,
    pub subtotal: Cents,
    pub discount: Cents,
    pub tax: Cents,
    /// What the client pays for it, with tax.
    pub total: Cents,
}

impl PricedLine {
    /// Without tax: what the studio earns with it, sooner or later.
    pub fn goods(&self) -> Result<Cents, AmountError> {
        self.total.minus(self.tax)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PricedOrder {
    pub lines: Vec<PricedLine>,
    pub subtotal: Cents,
    pub discount: Cents,
    pub tax: Cents,
    pub tip: Cents,
    pub total: Cents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderRefusal {
    Empty,
    /// A price, a discount or a tip below zero.
    BelowZero,
    Amount(AmountError),
}

impl fmt::Display for OrderRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("an order needs at least one line"),
            Self::BelowZero => f.write_str("an amount of an order is below zero"),
            Self::Amount(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for OrderRefusal {}

impl From<AmountError> for OrderRefusal {
    fn from(error: AmountError) -> Self {
        Self::Amount(error)
    }
}

/// Prices every line. The discount is spread over the lines by their size. A gift card has none,
/// and no tax: it is money kept for later, and what it buys is taxed then.
pub fn price_order(ask: &OrderAsk) -> Result<PricedOrder, OrderRefusal> {
    check(ask)?;
    let subtotals = ask
        .lines
        .iter()
        .map(|line| line.unit.times(line.quantity.get()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut spread = Spread::over(ask, &subtotals)?;
    let mut lines = Vec::with_capacity(ask.lines.len());
    for (line, subtotal) in ask.lines.iter().zip(&subtotals) {
        let discount = if line.sold == SoldAs::GiftCard {
            Cents::ZERO
        } else {
            spread.next(*subtotal)?
        };
        lines.push(price_line(line, *subtotal, discount, ask.tax)?);
    }
    let sum = |of: fn(&PricedLine) -> Cents| Cents::sum(lines.iter().map(of));
    Ok(PricedOrder {
        subtotal: sum(|line| line.subtotal)?,
        discount: sum(|line| line.discount)?,
        tax: sum(|line| line.tax)?,
        tip: ask.tip,
        total: sum(|line| line.total)?.plus(ask.tip)?,
        lines,
    })
}

fn check(ask: &OrderAsk) -> Result<(), OrderRefusal> {
    if ask.lines.is_empty() {
        return Err(OrderRefusal::Empty);
    }
    let discount = match ask.discount {
        Some(Discount::Amount(amount)) => amount,
        Some(Discount::Percent(_)) | None => Cents::ZERO,
    };
    let units = ask.lines.iter().map(|line| line.unit);
    if units
        .chain([discount, ask.tip])
        .any(|amount| amount < Cents::ZERO)
    {
        return Err(OrderRefusal::BelowZero);
    }
    Ok(())
}

/// A discount that is still to be given, and the goods it is still to be given on. Each line takes
/// its share of what is left, so the last one takes the last cent.
struct Spread {
    discount: Cents,
    goods: Cents,
}

impl Spread {
    fn over(ask: &OrderAsk, subtotals: &[Cents]) -> Result<Self, AmountError> {
        let lines = ask.lines.iter().zip(subtotals);
        let goods = Cents::sum(
            lines
                .filter(|(line, _)| line.sold != SoldAs::GiftCard)
                .map(|(_, subtotal)| *subtotal),
        )?;
        let discount = match ask.discount {
            None => Cents::ZERO,
            Some(Discount::Percent(bps)) => goods.share(bps, Rounding::HalfUp),
            Some(Discount::Amount(amount)) => amount.min(goods),
        };
        Ok(Self { discount, goods })
    }

    fn next(&mut self, subtotal: Cents) -> Result<Cents, AmountError> {
        let share = self.discount.portion(subtotal.size(), self.goods.size());
        // A line of nothing at the end would otherwise be given what is left of nothing.
        let share = share.min(subtotal);
        self.discount = self.discount.minus(share)?;
        self.goods = self.goods.minus(subtotal)?;
        Ok(share)
    }
}

fn price_line(
    line: &LineAsk,
    subtotal: Cents,
    discount: Cents,
    mode: TaxMode,
) -> Result<PricedLine, AmountError> {
    let after = subtotal.minus(discount)?;
    let tax = if line.sold == SoldAs::GiftCard {
        Cents::ZERO
    } else {
        line.tax.of(after, mode)
    };
    let total = match mode {
        TaxMode::None | TaxMode::Inclusive => after,
        TaxMode::Exclusive => after.plus(tax)?,
    };
    Ok(PricedLine {
        sold: line.sold,
        subtotal,
        discount,
        tax,
        total,
    })
}

/// When a discount code works, and how often it was used so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscountFacts {
    pub from: Timestamp,
    /// The first moment it no longer works.
    pub until: Option<Timestamp>,
    pub most: Option<NonZeroU32>,
    pub most_each: Option<NonZeroU32>,
    pub used: u32,
    pub used_by_buyer: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DiscountProblem {
    NotYet,
    Over,
    UsedUp,
    UsedByYou,
}

pub fn check_discount(facts: &DiscountFacts, now: Timestamp) -> Result<(), DiscountProblem> {
    let reached = |most: Option<NonZeroU32>, used| most.is_some_and(|most| used >= most.get());
    if now < facts.from {
        Err(DiscountProblem::NotYet)
    } else if facts.until.is_some_and(|until| now >= until) {
        Err(DiscountProblem::Over)
    } else if reached(facts.most, facts.used) {
        Err(DiscountProblem::UsedUp)
    } else if reached(facts.most_each, facts.used_by_buyer) {
        Err(DiscountProblem::UsedByYou)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderState {
    Open,
    AwaitingPayment,
    Paid,
    PartRefunded,
    Refunded,
    Void,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderEvent {
    PaymentStarted,
    /// All of it. An order of nothing is paid at once.
    Paid,
    /// Nobody will pay, and no payment can still arrive.
    GivenUp,
    /// Some of the money is back at the client, and some is still here.
    RefundedInPart,
    RefundedInFull,
    /// The only refund there was did not arrive.
    NothingRefunded,
}

/// The state does not allow what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAllowed;

impl OrderState {
    pub fn next(self, event: OrderEvent) -> Result<Self, NotAllowed> {
        match (self, event) {
            (Self::Open, OrderEvent::PaymentStarted) => Ok(Self::AwaitingPayment),
            (Self::Open | Self::AwaitingPayment, OrderEvent::Paid)
            | (Self::PartRefunded | Self::Refunded, OrderEvent::NothingRefunded) => Ok(Self::Paid),
            (Self::Open | Self::AwaitingPayment, OrderEvent::GivenUp) => Ok(Self::Void),
            // Also from the end, when one of several refunds did not arrive.
            (Self::Paid | Self::PartRefunded | Self::Refunded, OrderEvent::RefundedInPart) => {
                Ok(Self::PartRefunded)
            }
            (Self::Paid | Self::PartRefunded, OrderEvent::RefundedInFull) => Ok(Self::Refunded),
            _ => Err(NotAllowed),
        }
    }
}

/// A line of a paid order, and what became of it since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefundableLine {
    pub sold: SoldAs,
    /// With tax.
    pub paid: Cents,
    pub tax: Cents,
    /// Refunded before, with tax.
    pub refunded: Cents,
    pub tax_refunded: Cents,
    /// What the client has still to get, such as the value left on the pass.
    pub unearned: Cents,
}

impl RefundableLine {
    /// What can still be paid back, with tax.
    pub fn most(&self) -> Result<Cents, AmountError> {
        self.paid.minus(self.refunded)
    }
}

/// How money goes back to the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BackTo {
    /// The way it came.
    Original,
    Cash,
}

impl BackTo {
    pub fn tender(self, paid_with: Tender) -> Tender {
        match self {
            Self::Original => paid_with,
            Self::Cash => Tender::Cash,
        }
    }
}

/// What happens to the pass, the place or the gift card that the line gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AfterRefund {
    /// The client keeps it, and it is worth less.
    Keeps,
    /// It ends. What is left on it and not paid back stays with the studio.
    Ends,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefundRefusal {
    NotAboveZero,
    /// At most this much can still be paid back.
    MoreThanPaid {
        most: Cents,
    },
    Amount(AmountError),
}

impl From<AmountError> for RefundRefusal {
    fn from(error: AmountError) -> Self {
        Self::Amount(error)
    }
}

/// Splits a refund of one line. Tax goes back in proportion. A client who keeps the pass gets a
/// lower price for all of it, so both the used and the unused part shrink. When the pass ends, the
/// unused part is paid back first, and the rest of it stays on the pass that ended.
pub fn refund_line(
    line: &RefundableLine,
    amount: Cents,
    after: AfterRefund,
) -> Result<RefundParts, RefundRefusal> {
    let most = line.most()?;
    if amount <= Cents::ZERO {
        return Err(RefundRefusal::NotAboveZero);
    }
    if amount > most {
        return Err(RefundRefusal::MoreThanPaid { most });
    }
    let refunded = line.refunded.plus(amount)?;
    let tax_until_now = line.tax.portion(refunded.size(), line.paid.size());
    // After a refund that did not arrive, more of the tax may be back than belongs to the rest.
    let tax = tax_until_now.minus(line.tax_refunded)?.max(Cents::ZERO);
    let goods = amount.minus(tax)?;
    let goods_left = most.minus(line.tax.minus(line.tax_refunded)?)?;
    let unearned_left = line.unearned.min(goods_left);
    let unearned = match after {
        AfterRefund::Keeps => unearned_left.portion(goods.size(), goods_left.size()),
        AfterRefund::Ends => unearned_left.min(goods),
    };
    Ok(RefundParts {
        sold: line.sold,
        tax,
        unearned,
        earned: goods.minus(unearned)?,
    })
}

/// What the buyer gets once a line is paid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Fulfilment {
    /// A visit or a pack, for the person the line is for.
    Pass,
    /// A period of a membership. The first one begins the membership.
    Membership,
    /// Signing up for a membership, which is paid once.
    SignUpFee,
    /// A place in all that is left of a course.
    Course,
    /// It is handed over, or it is a fee. Nothing is left to give.
    Nothing,
}

/// How a product is sold at the desk. `None`: it is sold in another way, because more is needed
/// than money, such as a room that is free.
pub fn sold_at_desk(kind: ProductKind) -> Option<(SoldAs, Fulfilment)> {
    match kind {
        ProductKind::DropIn | ProductKind::Pack => Some((SoldAs::Classes, Fulfilment::Pass)),
        ProductKind::Retail => Some((SoldAs::Retail, Fulfilment::Nothing)),
        ProductKind::Fee => Some((SoldAs::Fee, Fulfilment::Nothing)),
        ProductKind::Membership => Some((SoldAs::Memberships, Fulfilment::Membership)),
        ProductKind::Course => Some((SoldAs::Courses, Fulfilment::Course)),
        ProductKind::GiftCard | ProductKind::Rental => None,
    }
}

#[cfg(test)]
mod tests;
