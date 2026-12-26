//! What came into a merchant's balance at Stripe and what left it, for the books.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use openmind_core::money::{Cents, Money};
use openmind_ports::http::Method;
use openmind_ports::payments::{MoneyMove, Moved, MovesAsk, MovesPage, PaymentOf};
use openmind_ports::service::{SafeCode, ServiceFault, Step};
use serde::Deserialize;

use super::wire::{List, Metadata, currency};
use super::{PAGE, Stripe, changed};

const MOVES: Step = Step("stripe.list_moves");

#[derive(Deserialize)]
struct BalanceLine {
    id: String,
    amount: Cents,
    created: i64,
    currency: String,
    fee: Cents,
    fee_details: Vec<FeePart>,
    #[serde(rename = "type")]
    kind: String,
    source: Option<Source>,
}

#[derive(Deserialize)]
struct FeePart {
    amount: Cents,
    #[serde(rename = "type")]
    kind: String,
}

/// A charge, a refund, a dispute or a payout. We ask for the whole of it. Stripe copies what we said
/// about a payment to its charge.
#[derive(Deserialize)]
struct Source {
    id: String,
    object: String,
    payment_intent: Option<String>,
    metadata: Option<Metadata>,
    /// The first second of the day, by UTC.
    arrival_date: Option<i64>,
}

impl Source {
    fn payment(&self) -> PaymentOf {
        let known_as = self.payment_intent.as_deref();
        PaymentOf {
            payment: known_as.and_then(|known_as| known_as.parse().ok()),
            ours: self.metadata.as_ref().and_then(Metadata::payment),
        }
    }

    fn refund(&self) -> Moved {
        Moved::Refund {
            of: self.payment(),
            refund: self.id.parse().ok(),
            ours: self.metadata.as_ref().and_then(Metadata::refund),
        }
    }
}

fn day(second: i64) -> Option<Date> {
    let at = Timestamp::from_second(second).ok()?;
    Some(TimeZone::UTC.to_datetime(at).date())
}

impl BalanceLine {
    fn what(&self) -> Option<Moved> {
        let source = self.source.as_ref();
        let payment = || source.map(Source::payment).unwrap_or_default();
        let disputed = source.is_some_and(|source| source.object == "dispute");
        Some(match self.kind.as_str() {
            "charge" | "payment" => Moved::Payment(payment()),
            "refund" | "payment_refund" | "refund_failure" => source.map_or(
                Moved::Refund {
                    of: PaymentOf::default(),
                    refund: None,
                    ours: None,
                },
                Source::refund,
            ),
            "adjustment" if disputed => Moved::Dispute(payment().payment),
            "payout" | "payout_cancel" | "payout_failure" => Moved::Payout {
                payout: source?.id.parse().ok()?,
                arrives_on: day(source?.arrival_date?)?,
                is_return: self.kind != "payout",
            },
            "stripe_fee" | "stripe_fx_fee" | "tax_fee" => Moved::ProviderFee,
            other => Moved::Other(SafeCode::read(other)),
        })
    }

    fn seen(&self) -> Option<MoneyMove> {
        let ours = self.fee_details.iter();
        let ours = ours.filter(|part| part.kind == "application_fee");
        let platform_fee = Cents::sum(ours.map(|part| part.amount)).ok()?;
        Some(MoneyMove {
            id: self.id.parse().ok()?,
            at: Timestamp::from_second(self.created).ok()?,
            what: self.what()?,
            money: Money {
                amount: self.amount,
                currency: currency(&self.currency)?,
            },
            processing_fee: self.fee.minus(platform_fee).ok()?,
            platform_fee,
        })
    }
}

impl Stripe {
    pub(super) async fn balance_lines(&self, ask: &MovesAsk) -> Result<MovesPage, ServiceFault> {
        let mut url = self
            .address
            .clone()
            .step("balance_transactions")
            .query("limit", PAGE)
            .query("expand[]", "data.source")
            .query("created[gte]", &ask.from.as_second().to_string())
            .query("created[lt]", &ask.until.as_second().to_string());
        if let Some(after) = &ask.after {
            url = url.query("starting_after", after.as_str());
        }
        let request = self.request(Method::Get, url);
        let page: List<BalanceLine> = self.client.read(MOVES, request).await?;
        // One line that we cannot read stops the page, because the books would miss it.
        let moves: Option<Vec<_>> = page.data.iter().map(BalanceLine::seen).collect();
        let moves = moves.ok_or_else(|| changed(MOVES))?;
        let last = moves.last().map(|last| last.id.clone());
        if page.has_more && last.is_none() {
            return Err(changed(MOVES));
        }
        Ok(MovesPage {
            moves,
            next: last.filter(|_| page.has_more),
        })
    }
}
