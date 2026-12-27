//! What our own files say: the same shape that is read, written out again. So another instance of
//! Openmind takes it in, and any spreadsheet opens it.

use super::ImportPart;
use super::columns::{Field, fields_of};
use super::record::Record;

/// The headers of a file about something. Our reader always knows them.
pub fn fields(part: ImportPart) -> impl Iterator<Item = Field> {
    fields_of(part).iter().map(|(field, _)| *field)
}

/// Such as `1234.50` for 123450 cents.
fn amount(cents: &str) -> String {
    let (sign, digits) = cents
        .strip_prefix('-')
        .map_or(("", cents), |digits| ("-", digits));
    let digits = format!("{digits:0>3}");
    let (whole, rest) = digits
        .split_at_checked(digits.len().saturating_sub(2))
        .unwrap_or(("0", "00"));
    format!("{sign}{whole}.{rest}")
}

/// One row, a cell for each field.
pub fn cells(part: ImportPart, record: &Record) -> Vec<String> {
    let cell = |field| {
        let text = record.text(field).unwrap_or_default();
        let is_money = matches!(
            field,
            Field::Price | Field::ValueLeft | Field::Amount | Field::Total
        );
        if is_money && !text.is_empty() {
            amount(text)
        } else {
            text.to_owned()
        }
    };
    fields(part).map(cell).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_has_its_point() {
        for (cents, written) in [
            ("0", "0.00"),
            ("5", "0.05"),
            ("123450", "1234.50"),
            ("-1250", "-12.50"),
        ] {
            assert_eq!(amount(cents), written);
        }
    }
}
