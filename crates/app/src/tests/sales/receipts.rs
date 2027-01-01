//! The emails about what someone bought, and what went back to them.

use openmind_ports::messages::OutgoingMessage;

use super::super::telling::{give_bo_an_address, mail};
use super::*;

impl Till {
    /// Bo has an address, and reads this language.
    fn writes_to_bo(language: &str) -> Self {
        let till = Self::open();
        give_bo_an_address(&till.office);
        till.office.studio.script(match language {
            "es" => "UPDATE people SET locale = 'es-US';",
            _ => "UPDATE people SET locale = 'en-US';",
        });
        till
    }

    fn mail(&mut self) -> Vec<OutgoingMessage> {
        mail(&mut self.office)
    }
}

fn only(mail: Vec<OutgoingMessage>) -> OutgoingMessage {
    let [one] = <[_; 1]>::try_from(mail).unwrap();
    one
}

#[test]
fn a_receipt_says_what_was_bought_and_how_it_was_paid() {
    let mut till = Till::writes_to_bo("en");
    let order = till.starts(&StartSale {
        tip: cents(500),
        discount: Some(SaleDiscount::Amount {
            amount: cents(1_000),
        }),
        ..cart(vec![line(&till.pack, 1), line(&till.mat, 2)])
    });
    assert_eq!(till.mail(), []);
    let rest = order.total.get() - 2_000;
    let check = DeskPayment {
        with: DeskTender::Check,
        amount: cents(rest),
    };
    assert!(till.pays(&order.order_id, vec![cash(2_000), check]).is_ok());
    let letter = only(till.mail());
    assert_eq!(letter.to.as_str(), "bo@example.com");
    assert_eq!(letter.subject, "Harbour Yoga: Your receipt, number 1");
    let lines = [
        "Hi Bo,",
        "",
        "Your receipt",
        "X, Harbour",
        "Number 1, Tuesday, January 5, 2027",
        "",
        "10 classes: $100.00",
        "2 × 10 classes: $60.00",
        "",
        "Discount: -$10.00",
        "Tax: $15.01",
        "Tip: $5.00",
        "Total: $170.01",
        "",
        "Paid in cash: $20.00",
        "Paid by check: $150.01",
        "",
        "You find everything you bought in your account.",
        "Your account: https://studio.example/account",
        "",
        "Harbour Yoga",
        "",
    ];
    assert_eq!(letter.text, lines.join("\n"));
    // Once.
    assert_eq!(till.mail(), []);
}

#[test]
fn a_refund_says_where_the_money_goes() {
    for (back_to, title, end) in [
        (
            BackTo::Cash,
            "Te devolvimos dinero",
            "Lo recibiste en efectivo.",
        ),
        (BackTo::Credit, "Tienes crédito nuevo", "Ahora es crédito"),
    ] {
        let mut till = Till::writes_to_bo("es");
        let order = till.sells(vec![line(&till.pack, 1)]);
        let receipt = only(till.mail());
        assert!(receipt.subject.contains("Tu recibo"), "{}", receipt.subject);
        till.refunds(&RefundOrder {
            back_to,
            ..back(&order, 0, 5_500)
        });
        let letter = only(till.mail());
        assert_eq!(letter.subject, format!("Harbour Yoga: {title}, $55.00"));
        assert!(letter.text.contains(end), "{}", letter.text);
    }
}

#[test]
fn a_guardian_reads_whose_purchase_it_was() {
    let mut till = Till::writes_to_bo("en");
    till.office.studio.script(
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay)
         VALUES ('per_00000000020000000000000000', 'per_00000000030000000000000000', 1, 1);",
    );
    let order = till.starts(&StartSale {
        buyer_id: Some(id(CY)),
        ..cart(vec![line(&till.mat, 1)])
    });
    let paid = vec![cash(order.total.get())];
    assert!(till.pays(&order.order_id, paid).is_ok());
    let letter = only(till.mail());
    let head = "Hi Bo,\n\nYour receipt\nFor Cy";
    assert!(letter.text.starts_with(head), "{}", letter.text);
}

#[test]
fn nobody_gets_the_receipt_of_someone_unknown() {
    let mut till = Till::writes_to_bo("en");
    let order = till.starts(&StartSale {
        buyer_id: None,
        ..cart(vec![line(&till.mat, 1)])
    });
    let paid = vec![cash(order.total.get())];
    assert!(till.pays(&order.order_id, paid).is_ok());
    assert_eq!(till.mail(), []);
}

#[test]
fn a_receipt_that_waited_for_a_paused_studio_still_comes_and_not_after_a_week() {
    for (days, count) in [(3, 1), (8, 0)] {
        let mut till = Till::writes_to_bo("en");
        till.sells(vec![line(&till.mat, 1)]);
        till.office
            .studio
            .script("UPDATE merchants SET state = 'paused';");
        assert_eq!(till.mail(), []);
        let later = jiff::SignedDuration::from_hours(days * 24);
        till.office.now = till.office.now.checked_add(later).unwrap();
        till.office
            .studio
            .script("UPDATE merchants SET state = 'live';");
        assert_eq!(till.mail().len(), count, "{days}");
    }
}

#[test]
fn tax_that_is_in_the_price_is_named_below_the_total() {
    let mut till = Till::writes_to_bo("en");
    let inside = "UPDATE merchants SET tax_mode = 'inclusive';";
    till.office.studio.script(inside);
    till.sells(vec![line(&till.mat, 1)]);
    let letter = only(till.mail());
    let end = "Total: $30.00\nTax in it: $2.73\n\nPaid in cash: $30.00";
    assert!(letter.text.contains(end), "{}", letter.text);
}
