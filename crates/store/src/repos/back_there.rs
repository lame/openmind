//! What staff paid back in the pages of the provider, and not here.

/// So much of the payment of that row, which has a `payment_id` and an `order_id`. What came back
/// since does not count. The list of kinds is that of the index, and SQLite takes it only if something
/// is asked of the time as well.
macro_rules! paid_back_there {
    ($payment:literal) => {
        concat!(
            "(SELECT CASE WHEN sum(l.amount_cents) < 0 THEN -sum(l.amount_cents) ELSE 0 END
              FROM orders AS o CROSS JOIN balance_lines AS l
              WHERE o.order_id = ",
            $payment,
            ".order_id AND l.merchant_id = o.merchant_id
                AND l.at >= 0 AND l.kind IN ('paid_back_there','dispute','unknown')
                AND l.kind = 'paid_back_there' AND l.payment_id = ",
            $payment,
            ".payment_id)"
        )
    };
}
pub(super) use paid_back_there;

#[cfg(test)]
mod tests {
    use openmind_ports::database::{Database as _, Row, Sql as _};

    use openmind_testkit::sqlite::Sqlite;

    #[test]
    fn it_is_found_without_reading_every_line_of_a_merchant() {
        let database = Sqlite::new().unwrap();
        let steps = crate::migrations::ALL;
        crate::migrations::migrate(&database, steps, jiff::Timestamp::UNIX_EPOCH).unwrap();
        let sql = concat!(
            "EXPLAIN QUERY PLAN SELECT ",
            paid_back_there!("p"),
            " AS n FROM payments AS p WHERE order_id = 'o'"
        );
        let step = |row: &dyn Row| row.text("detail");
        let steps = database.look(|tx| tx.rows(sql, &[], step)).unwrap();
        assert!(steps.iter().any(|step| step.contains("balance_lines_look")));
    }
}
