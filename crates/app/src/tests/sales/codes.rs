//! What discount codes and plans brought in, in sales and in money.

use openmind_contract::arrivals::{GetPlanResult, NoteArrival, PlanResult};
use openmind_contract::codes::{
    CodeResult, CodeResults, MarketingCodeInfo, MarketingCodes, SetPlanOfCode,
};
use openmind_contract::discounts::{DiscountCreated, DiscountPlan};
use openmind_contract::links::{CreateShortLink, ShortLinkInfo};
use openmind_contract::marketing::{CreateMarketingPlan, MarketingPlanCreated};
use openmind_core::id::{Discount, MarketingPlan};

use super::super::discounts::ten_percent;
use super::*;
use crate::marketing::codes::{GetCodeResults, ListMarketingCodes};
use crate::marketing::links::follow;

/// A shop with a plan and a code for 10% less.
struct Hub {
    till: Till,
    plan: Id<MarketingPlan>,
    code: Id<Discount>,
}

/// From where, how many sales, of these to new clients, and what came in.
type Row = (String, u32, u32, i64);

fn row(source: &str, sales: u32, new_clients: u32, income: i64) -> Row {
    (source.to_owned(), sales, new_clients, income)
}

impl Hub {
    fn open() -> Self {
        let till = Till::open();
        let plan = Self::plan(&till, "January launch");
        let code = Self::code(&till, "SUMMER-10");
        Self { till, plan, code }
    }

    fn plan(till: &Till, name: &str) -> Id<MarketingPlan> {
        let wanted = CreateMarketingPlan {
            name: name.to_owned(),
            ..CreateMarketingPlan::example()
        };
        read::<MarketingPlanCreated>(till.office.act(ANA, &wanted)).plan_id
    }

    fn code(till: &Till, code: &str) -> Id<Discount> {
        let made = till.office.makes(DiscountPlan {
            code: code.to_owned(),
            ..ten_percent()
        });
        read::<DiscountCreated>(made).discount_id
    }

    fn puts(&self, plan_id: Option<&Id<MarketingPlan>>) -> Outcome {
        let put = SetPlanOfCode {
            discount_id: self.code.clone(),
            plan_id: plan_id.cloned(),
        };
        self.till.office.act(ANA, &put)
    }

    /// A pack in cash: $90 with the code and $100 without, and 10% tax.
    fn sells(&self, buyer: Option<u8>, code: Option<&str>) -> OrderInfo {
        let pack = SaleLine {
            for_person_id: Some(id(BO)),
            ..line(&self.till.pack, 1)
        };
        let order = self.till.starts(&StartSale {
            buyer_id: buyer.map(id),
            discount: code.map(|code| SaleDiscount::Code {
                code: code.to_owned(),
            }),
            ..cart(vec![pack])
        });
        read(
            self.till
                .pays(&order.order_id, vec![cash(order.total.get())]),
        )
    }

    fn comes(&self, person: u8, source: &str) {
        let link = CreateShortLink {
            source: source.to_owned(),
            plan_id: Some(self.plan.clone()),
            ..CreateShortLink::example()
        };
        assert!(self.till.office.act(ANA, &link).is_ok());
        // Chance is always the same here, so each link would get the same code.
        self.till
            .office
            .studio
            .script("UPDATE short_links SET code = source");
        let came = NoteArrival {
            source: source.to_owned(),
            ..NoteArrival::example()
        };
        assert!(self.till.office.act(person, &came).is_ok());
    }

    fn brought(&self, plan: &Id<MarketingPlan>) -> Vec<Row> {
        let asked = format!("plan_id={plan}");
        let office = &self.till.office;
        let result: PlanResult = read(office.ask::<GetPlanResult>(ANA, pairs(&asked)));
        let all = result.income.iter().map(|one| one.amount.get());
        let rows: Vec<_> = result
            .by_source
            .into_iter()
            .map(|one| {
                let income = one.income.iter().map(|one| one.amount.get()).sum();
                let counts = one.counts;
                (one.source, counts.sales, counts.new_clients, income)
            })
            .collect();
        let sum = |rows: &[Row]| rows.iter().map(|row| row.3).sum::<i64>();
        assert_eq!(all.sum::<i64>(), sum(&rows));
        rows
    }

    fn listed(&self) -> MarketingCodeInfo {
        let codes: MarketingCodes = read(self.till.office.look::<ListMarketingCodes>(ANA));
        let one = codes.items.into_iter().find(|one| one.code == "SUMMER-10");
        one.unwrap()
    }

    /// Sales, new clients, income and what was given.
    fn result(&self) -> (u32, u32, i64, i64) {
        self.result_for(ANA)
    }

    fn result_for(&self, person: u8) -> (u32, u32, i64, i64) {
        let seen = self.till.office.look::<GetCodeResults>(person);
        let one = read::<CodeResults>(seen).items.into_iter().next();
        one.map_or((0, 0, 0, 0), |one: CodeResult| {
            let [income, given] = [one.income, one.given].map(Cents::get);
            (one.sales, one.new_clients, income, given)
        })
    }
}

#[test]
fn a_code_shows_what_was_sold_with_it() {
    let hub = Hub::open();
    assert_eq!(hub.result(), (0, 0, 0, 0));
    hub.sells(Some(BO), Some("SUMMER-10"));
    hub.sells(Some(BO), Some("SUMMER-10"));
    hub.sells(None, Some("SUMMER-10"));
    hub.sells(Some(BO), None);
    // Nobody paid this one.
    let _ = hub.till.starts(&StartSale {
        discount: Some(SaleDiscount::Code {
            code: "SUMMER-10".to_owned(),
        }),
        ..cart(vec![line(&hub.till.mat, 1)])
    });
    assert_eq!(hub.result(), (3, 1, 27_000, 3_000));
    assert!(hub.listed().works);
}

#[test]
fn what_is_given_back_is_no_income() {
    let hub = Hub::open();
    let order = hub.sells(Some(BO), Some("SUMMER-10"));
    // $49.50 with the tax is $45 without it.
    hub.till.refunds(&back(&order, 0, 4_950));
    assert_eq!(hub.result(), (1, 1, 4_500, 1_000));
    hub.till.refunds(&back(&order, 0, 4_950));
    assert_eq!(hub.result(), (0, 0, 0, 0));
    // So the next one is their first.
    hub.sells(Some(BO), Some("SUMMER-10"));
    assert_eq!(hub.result(), (1, 1, 9_000, 1_000));
}

#[test]
fn what_goes_back_as_credit_stays_and_counts_once() {
    let hub = Hub::open();
    let order = hub.sells(Some(BO), Some("SUMMER-10"));
    hub.till.refunds(&RefundOrder {
        back_to: BackTo::Credit,
        ..back(&order, 0, 9_900)
    });
    assert_eq!(hub.result(), (0, 0, 9_000, 0));
    let again = hub.till.starts(&StartSale {
        discount: Some(SaleDiscount::Code {
            code: "SUMMER-10".to_owned(),
        }),
        ..cart(vec![line(&hub.till.pack, 1)])
    });
    let credit = DeskPayment {
        with: DeskTender::Credit,
        amount: again.total,
    };
    assert!(hub.till.pays(&again.order_id, vec![credit]).is_ok());
    assert_eq!(hub.result(), (1, 1, 9_000, 1_000));
}

#[test]
fn tips_are_no_income_and_a_sale_for_nothing_is_a_sale() {
    let hub = Hub::open();
    let tipped = hub.till.starts(&StartSale {
        tip: cents(700),
        discount: Some(SaleDiscount::Code {
            code: "SUMMER-10".to_owned(),
        }),
        ..cart(vec![line(&hub.till.mat, 1)])
    });
    let paid = vec![cash(tipped.total.get())];
    assert!(hub.till.pays(&tipped.order_id, paid).is_ok());
    assert_eq!(hub.result(), (1, 1, 2_700, 300));
    let script = "UPDATE discounts SET value = 10000";
    hub.till.office.studio.script(script);
    let free = hub.till.starts(&StartSale {
        buyer_id: None,
        discount: Some(SaleDiscount::Code {
            code: "SUMMER-10".to_owned(),
        }),
        ..cart(vec![line(&hub.till.mat, 1)])
    });
    assert!(hub.till.pays(&free.order_id, Vec::new()).is_ok());
    assert_eq!(hub.result(), (2, 1, 2_700, 3_300));
}

#[test]
fn who_came_from_another_system_is_not_new() {
    let hub = Hub::open();
    hub.sells(Some(BO), Some("SUMMER-10"));
    hub.till.office.studio.script(
        "INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id, source,
           value_cents, state, created_at)
         SELECT 'ent_00000000090000000000000000', person_id, product_id, merchant_id, 'import', 0,
           'expired', 0 FROM entitlements LIMIT 1",
    );
    assert_eq!(hub.result(), (1, 0, 9_000, 1_000));
}

#[test]
fn marketing_of_one_studio_sees_only_what_was_sold_there() {
    let hub = Hub::open();
    let office = &hub.till.office;
    office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'EUR',
           'Europe/Madrid', 'none', 'live', 1, 0);
         INSERT INTO studios SELECT 'stu_00000000070000000000000000', style,
           'mer_00000000020000000000000000', 'bay-7', 'Bay', time_zone, locale, policy_json, state, 0, 1
         FROM studios LIMIT 1;",
    );
    hub.sells(Some(BO), Some("SUMMER-10"));
    assert!(office.give(ANA, CY, Role::Marketer, Some(7)).is_ok());
    assert_eq!(hub.result_for(CY), (0, 0, 0, 0));
    let codes: MarketingCodes = read(office.look::<ListMarketingCodes>(CY));
    assert_eq!(codes.items, []);
    let put = SetPlanOfCode {
        discount_id: hub.code.clone(),
        plan_id: Some(hub.plan.clone()),
    };
    assert_eq!(code(office.act(CY, &put)), Some(ProblemCode::NotFound));
    assert!(office.act(ANA, &put).is_ok());
    let asked = format!("plan_id={}", hub.plan);
    let result: PlanResult = read(office.ask::<GetPlanResult>(CY, pairs(&asked)));
    assert_eq!((result.all.sales, result.income), (0, Vec::new()));
}

#[test]
fn what_a_gift_card_pays_came_in_before() {
    let hub = Hub::open();
    let mat = hub.till.starts(&cart(vec![line(&hub.till.mat, 1)]));
    assert_eq!(mat.total, cents(3_300));
    let paid = vec![cash(1_650), cash(1_650)];
    assert!(hub.till.pays(&mat.order_id, paid).is_ok());
    hub.comes(BO, "instagram");
    hub.till.office.studio.script(
        "UPDATE payments SET tender = 'gift_card'
         WHERE payment_id = (SELECT max(payment_id) FROM payments)",
    );
    assert_eq!(hub.brought(&hub.plan), [row("instagram", 1, 1, 1_500)]);
}

/// A tenth of the goods is added as tax. So of 5 cents from a gift card, 4.55 went for the mat. In
/// some currencies a usual price has many digits, and the last one is still right.
#[test]
fn the_share_that_a_gift_card_pays_is_rounded_half_up() {
    for (price, by_card, income) in [
        (3_000, 5, 2_995),
        (3_000, 6, 2_995),
        (50_000_000_000, 5, 49_999_999_995),
        (50_000_000_000, 54_999_999_995, 5),
    ] {
        let hub = Hub::open();
        let mat = hub.till.office.sells(&CreateProduct {
            tax_rate_id: Some(id(1)),
            ..mat(price)
        });
        let order = hub.till.starts(&cart(vec![line(&mat, 1)]));
        let rest = order.total.get().checked_sub(by_card).unwrap();
        let paid = vec![cash(rest), cash(by_card)];
        assert!(hub.till.pays(&order.order_id, paid).is_ok());
        hub.comes(BO, "instagram");
        let script = "UPDATE payments SET tender = 'gift_card'
             WHERE payment_id = (SELECT max(payment_id) FROM payments)";
        hub.till.office.studio.script(script);
        assert_eq!(hub.brought(&hub.plan), [row("instagram", 1, 1, income)]);
    }
}

#[test]
fn a_sale_counts_for_the_plan_of_its_code_or_else_of_the_last_link() {
    let hub = Hub::open();
    let other = Hub::plan(&hub.till, "Spring");
    hub.comes(BO, "instagram");
    hub.sells(Some(BO), None);
    hub.sells(Some(BO), Some("SUMMER-10"));
    // The code has no plan, so the link counts.
    assert_eq!(hub.brought(&hub.plan), [row("instagram", 2, 1, 19_000)]);
    assert!(hub.puts(Some(&other)).is_ok());
    assert_eq!(hub.brought(&hub.plan), [row("instagram", 1, 1, 10_000)]);
    assert_eq!(hub.brought(&other), [row("code", 1, 0, 9_000)]);
    assert!(hub.puts(Some(&hub.plan)).is_ok());
    let both = [row("instagram", 2, 1, 19_000)];
    assert_eq!(hub.brought(&hub.plan), both);
    assert_eq!(hub.brought(&other), []);
}

#[test]
fn a_sale_to_nobody_known_counts_for_the_plan_of_its_code() {
    let hub = Hub::open();
    assert!(hub.puts(Some(&hub.plan)).is_ok());
    hub.sells(None, Some("SUMMER-10"));
    assert_eq!(hub.brought(&hub.plan), [row("code", 1, 0, 9_000)]);
    assert_eq!(hub.listed().plan_id, Some(hub.plan.clone()));
    assert!(hub.puts(None).is_ok());
    assert_eq!(hub.brought(&hub.plan), []);
    assert_eq!(hub.listed().plan_id, None);
}

#[test]
fn a_sale_counts_for_thirty_days_and_never_twice_for_a_membership() {
    let hub = Hub::open();
    hub.comes(BO, "instagram");
    hub.sells(Some(BO), None);
    hub.sells(Some(BO), None);
    let studio = &hub.till.office.studio;
    studio.script("UPDATE orders SET channel = 'billing' WHERE number = 2");
    assert_eq!(hub.brought(&hub.plan), [row("instagram", 1, 1, 10_000)]);
    studio.script("UPDATE plan_arrivals SET arrived_at = arrived_at - 30 * 86400000 - 1");
    assert_eq!(hub.brought(&hub.plan), [row("instagram", 0, 0, 0)]);
}

#[test]
fn a_link_brings_the_code_along_also_when_it_gets_another_name() {
    let hub = Hub::open();
    let office = &hub.till.office;
    let create = CreateShortLink {
        target: "https://a.example/prices".to_owned(),
        discount_id: Some(hub.code.clone()),
        ..CreateShortLink::example()
    };
    let link: ShortLinkInfo = read(office.act(ANA, &create));
    assert_eq!(link.discount_code.as_deref(), Some("SUMMER-10"));
    office
        .studio
        .script("UPDATE discounts SET code = 'JULY-10'");
    let address = follow(&office.studio.store, &link.code, office.now)
        .unwrap()
        .unwrap();
    assert!(address.ends_with("&utm_medium=social&discount=JULY-10"));
    // Nobody is sent on with a code that is over.
    office
        .studio
        .script("UPDATE discounts SET until_at = from_at");
    let address = follow(&office.studio.store, &link.code, office.now);
    assert!(!address.unwrap().unwrap().contains("discount"));
    let unknown = CreateShortLink {
        discount_id: Some(id(9)),
        ..create
    };
    assert_eq!(code(office.act(ANA, &unknown)), Some(ProblemCode::NotFound));
}

#[test]
fn only_marketing_sees_codes_and_puts_them_in_plans() {
    let hub = Hub::open();
    let office = &hub.till.office;
    assert!(office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    let looked = office.look::<ListMarketingCodes>(CY);
    assert_eq!(code(looked), Some(ProblemCode::NotAllowed));
    let put = SetPlanOfCode {
        discount_id: hub.code.clone(),
        plan_id: Some(id(9)),
    };
    assert_eq!(code(office.act(CY, &put)), Some(ProblemCode::NotAllowed));
    assert_eq!(code(office.act(ANA, &put)), Some(ProblemCode::NotFound));
}
