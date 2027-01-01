//! Clients who bring a friend: what each side gets, the code of a client, and the reward once the
//! friend has come.

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::referrals::{
    MyReferral, MyReferrals, ReferralCode, ReferralOffer, ReferralPromise, ReferralResult,
    ReferralResults, SetReferralOffer, StartReferring,
};
use openmind_core::access::{ApiScope, Need};
use openmind_core::business::Business;
use openmind_core::credit::CreditReason;
use openmind_core::discount::DiscountCode;
use openmind_core::id::{CreditMove, Id, Merchant, Person};
use openmind_core::money::Cents;
use openmind_core::order::Discount;
use openmind_core::referral::{
    COUNTS_AFTER, FriendFacts, FriendProblem, ReferralState, check_friend, outcome,
};
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::orders::OrderRow;
use openmind_ports::repos::referrals::{
    Brought, DueReferral, ReferralOfferRow, ReferralRow, ReferralSums,
};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{kept, makes, own_studios};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::books::keeper;
use crate::credit::{Gift, give, studios_of};
use crate::discounts::{read_off, shown};
use crate::form::Form;
use crate::lines::follows;
use crate::products::runs_offer;
use crate::sales::is_here;

/// The reward is credit, so nothing is promised while the old system still keeps that.
const REWARDED_WITH: Business = Business::Classes;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetReferralResults {}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyReferrals {}

/// What a sale to a friend gets off, and what is promised for it.
#[derive(Debug)]
pub struct Friend {
    pub off: Discount,
    referrer: Id<Person>,
    reward: Cents,
}

/// Whom they look after, and who looks after them.
fn family(person: &Id<Person>, repos: &dyn Repos) -> Result<Vec<Id<Person>>, DbFault> {
    let guardians = repos.directory().guardians(person)?.into_iter();
    let dependents = repos.directory().dependents(person)?.into_iter();
    let guardians = guardians.map(|row| row.guardian);
    Ok(guardians
        .chain(dependents.map(|row| row.dependent))
        .collect())
}

/// Whether they are the same person to us, or share an address or a family. Two parents of one child
/// do, and so do two children of one parent.
fn are_close(one: &Id<Person>, other: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    if one == other || repos.referrals().share_address(one, other)? {
        return Ok(true);
    }
    let (near, far) = (family(one, repos)?, family(other, repos)?);
    Ok(near.contains(other) || near.iter().any(|person| far.contains(person)))
}

/// What there is to know about everyone who gets something from the sale. If one of them is no new
/// client, the sale brings no new client either.
fn facts(
    referrer: &Id<Person>,
    buyer: &Id<Person>,
    others: &[&Id<Person>],
    repos: &dyn Repos,
) -> Result<FriendFacts, DbFault> {
    let mut facts = FriendFacts {
        has_begun: repos.referrals().has_begun(buyer)?,
        ..FriendFacts::default()
    };
    for person in others.iter().copied().chain([buyer]) {
        facts.is_close |= are_close(referrer, person, repos)?;
        facts.is_known |= repos.orders().is_known(person)?;
    }
    Ok(facts)
}

/// What the typed code gives, if it is the code of a client. `None` for any other.
pub fn find(
    typed: &str,
    merchant: &Id<Merchant>,
    buyer: Option<&Id<Person>>,
    others: &[&Id<Person>],
    repos: &dyn Repos,
) -> Result<Option<Friend>, Stop> {
    let Ok(code) = typed.parse::<DiscountCode>() else {
        return Ok(None);
    };
    let Some(referrer) = repos.referrals().whose(&code)? else {
        return Ok(None);
    };
    if follows(REWARDED_WITH, merchant, repos)? {
        return Err(ProblemCode::DiscountOver.into());
    }
    let offers = repos.referrals().offers()?.into_iter();
    let mut offers = offers.filter(|row| row.is_on && row.merchant == *merchant);
    let offer = offers.next().ok_or(ProblemCode::DiscountOver)?;
    if !is_here(&referrer, repos)? {
        return Err(ProblemCode::DiscountOver.into());
    }
    let Some(buyer) = buyer else {
        // Nobody knows whether they are new.
        return Err(Refusal::fields(&[("buyer_id", FieldCode::Missing)]).into());
    };
    check_friend(facts(&referrer, buyer, others, repos)?).map_err(|problem| match problem {
        FriendProblem::NotNew => ProblemCode::OnlyNewClients,
        FriendProblem::Begun => ProblemCode::DiscountUsed,
    })?;
    Ok(Some(Friend {
        off: offer.off,
        referrer,
        reward: offer.reward,
    }))
}

/// Keeps who brought the buyer of this order. A friend comes once, so a sale where the code gives
/// nothing does not use it up.
pub fn note(
    friend: Friend,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if order.discount == Cents::ZERO {
        return Err(ProblemCode::CodeGivesNothing.into());
    }
    let buyer = order.buyer.clone();
    let row = ReferralRow {
        order: order.id.clone(),
        merchant: order.merchant.clone(),
        referrer: friend.referrer,
        friend: buyer.ok_or_else(|| Refusal::wrong("buyer_id"))?,
        reward: friend.reward,
        state: ReferralState::Waiting,
        created_at: ask.now,
    };
    Ok(repos.referrals().add(&row)?)
}

/// Gives the clients what they were promised, for friends who have come. Answers whether there may
/// be more.
pub fn reward(most: u32, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    let came_by = ask.now.checked_sub(COUNTS_AFTER);
    let came_by = came_by.map_err(|_| DbFault::TooLarge)?;
    let due = repos.referrals().due(came_by, most)?;
    let more = u32::try_from(due.len()).unwrap_or(most) >= most;
    for one in due {
        let mut state = outcome(one.sale, one.has_come);
        let mut credit = None;
        if state == ReferralState::Rewarded {
            credit = pay(&one, repos, ask)?;
            if credit.is_none() {
                state = ReferralState::Refused;
            }
        }
        let order = &one.row.order;
        repos.referrals().settle(order, state, credit.as_ref())?;
    }
    Ok(more)
}

/// `None` if nobody owes it any more.
fn pay(
    one: &DueReferral,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Id<CreditMove>>, Stop> {
    let row = &one.row;
    let Some(books) = keeper(repos, &row.merchant)? else {
        return Ok(None);
    };
    let gift = Gift {
        merchant: &row.merchant,
        studio: &one.studio,
        person: &row.referrer,
        amount: row.reward,
        reason: CreditReason::Referral,
        note: None,
    };
    Ok(Some(give(gift, &books, repos, ask)?))
}

fn offer_shown(row: &ReferralOfferRow) -> ReferralOffer {
    ReferralOffer {
        is_on: row.is_on,
        off: shown(row.off),
        reward: row.reward,
        version: row.version,
    }
}

impl Query for GetReferralResults {
    type Answer = ReferralResults;
    const FACTS: Facts = Facts {
        name: "referral_results",
        path: "/api/v1/marketing/referrals",
        title: "Clients who bring a friend",
        description: "What a client gets for bringing a friend and what the friend gets off, and what came of it: friends, money and rewards, in the studios where the caller does marketing.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ReferralResults, Stop> {
        let studios = own_studios(repos, ask)?;
        let own = repos.codes().sellers(&studios)?;
        let offers = repos.referrals().offers()?;
        let sums = repos.referrals().sums(&studios)?;
        let sellers = repos.books().merchants()?.into_iter();
        let items = sellers.filter(|one| own.contains(&one.id)).map(|seller| {
            let offer = offers.iter().find(|row| row.merchant == seller.id);
            let sum = sums.iter().find(|row| row.merchant == seller.id);
            result(seller, offer, sum)
        });
        Ok(ReferralResults {
            items: items.collect(),
        })
    }
}

fn result(
    seller: MerchantRow,
    offer: Option<&ReferralOfferRow>,
    sum: Option<&ReferralSums>,
) -> ReferralResult {
    let amount = |read: fn(&ReferralSums) -> Cents| sum.map_or(Cents::ZERO, read);
    let count = |read: fn(&ReferralSums) -> u32| sum.map_or(0, read);
    ReferralResult {
        merchant_id: seller.id,
        merchant_name: seller.name,
        currency: seller.currency.to_string(),
        offer: offer.map(offer_shown),
        friends: count(|row| row.friends),
        rewarded: count(|row| row.rewarded),
        income: amount(|row| row.income),
        given: amount(|row| row.given),
        rewards: amount(|row| row.rewards),
    }
}

impl Command for SetReferralOffer {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_referral_offer",
        path: "/api/v1/marketing/referrals/set-offer",
        title: "Say what bringing a friend gives",
        description: "Turns the codes of clients on or off, and says what a friend gets off the first sale and what credit the client gets once the friend has come. The credit is a cost in the books. Whoever was brought before a change keeps what was promised then.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            merchant_id: Id::example(1),
            is_on: true,
            off: openmind_contract::discounts::CodeOff::Percent { bps: 1_000.into() },
            reward: Cents::new(2_000).unwrap_or(Cents::ZERO),
            version: 0,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut sellers = repos.books().merchants()?.into_iter();
        if !sellers.any(|one| one.id == self.merchant_id) {
            return Err(ProblemCode::NotFound.into());
        }
        let off = read_off(self.off).ok_or_else(|| Refusal::wrong("off"));
        let mut form = Form::default();
        form.check("off", off.is_ok());
        form.check("reward", self.reward > Cents::ZERO);
        form.finish()?;
        let row = ReferralOfferRow {
            merchant: self.merchant_id.clone(),
            is_on: self.is_on,
            off: off?,
            reward: self.reward,
            version: self.version,
        };
        kept(repos.referrals().set_offer(&row)?)?;
        let merchant = row.merchant;
        let event = DomainEvent::ReferralOfferChanged { merchant };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

fn link(code: &DiscountCode, ask: &Ask<'_>) -> String {
    format!("{}/prices?discount={}", ask.origin, code.as_str())
}

/// `None` where nothing is promised and nobody was brought.
fn mine(
    seller: MerchantRow,
    offers: &[ReferralOfferRow],
    brought: &[Brought],
    repos: &dyn Repos,
) -> Result<Option<MyReferral>, DbFault> {
    let is_live = seller.live(Some(REWARDED_WITH)).is_some();
    let mut offers = offers.iter();
    let offer = offers.find(|row| is_live && row.is_on && row.merchant == seller.id);
    let brought = brought.iter().find(|row| row.merchant == seller.id);
    if offer.is_none() && brought.is_none() {
        return Ok(None);
    }
    Ok(Some(MyReferral {
        studio_ids: studios_of(&seller.id, repos)?,
        merchant_id: seller.id,
        merchant_name: seller.name,
        currency: seller.currency.to_string(),
        offer: offer.map(|row| ReferralPromise {
            off: shown(row.off),
            reward: row.reward,
        }),
        waiting: brought.map_or(0, |row| row.waiting),
        rewarded: brought.map_or(0, |row| row.rewarded),
        rewards: brought.map_or(Cents::ZERO, |row| row.rewards),
    }))
}

impl Query for GetMyReferrals {
    type Answer = MyReferrals;
    const FACTS: Facts = Facts {
        name: "my_referrals",
        path: "/api/v1/me/referrals",
        title: "Friends I bring",
        description: "The code that the person who asks can pass on to friends, what it gives both of them, and how many friends came. It never says who they are.",
        from: CalledFrom::StudioSites,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyReferrals, Stop> {
        let person = ask.person()?;
        let offers = repos.referrals().offers()?;
        let brought = repos.referrals().brought_by(person)?;
        let mut items = Vec::new();
        for seller in repos.books().merchants()? {
            items.extend(mine(seller, &offers, &brought, repos)?);
        }
        let code = repos.referrals().code_of(person)?;
        Ok(MyReferrals {
            link: code.as_ref().map(|code| link(code, ask)),
            code: code.map(|code| code.as_str().to_owned()),
            items,
        })
    }
}

impl Command for StartReferring {
    type Done = ReferralCode;
    const FACTS: Facts = Facts {
        name: "start_referring",
        path: "/api/v1/me/referrals/start",
        title: "Get a code for friends",
        description: "Gives the person who asks a code to pass on to friends, and a link that fills it in. Whoever has one keeps it.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ReferralCode, Stop> {
        let person = ask.person()?;
        let code = if let Some(code) = repos.referrals().code_of(person)? {
            code
        } else {
            let code = DiscountCode::personal(ask.random());
            repos.referrals().add_code(&code, person)?;
            let person = person.clone();
            let event = DomainEvent::StartedReferring { person };
            repos.events().add(&event, ask.actor, ask.now)?;
            code
        };
        Ok(ReferralCode {
            link: link(&code, ask),
            code: code.as_str().to_owned(),
        })
    }
}
