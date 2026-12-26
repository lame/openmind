//! What a website of the studio hands to our payment box, in the part of its address that no server
//! sees. It opens the payment of one order and nothing else.

use jiff::Timestamp;

use crate::id::{Id, Order};
use crate::keys::{Purpose, RootKey, same};
use crate::secret::Secret;

const TICKET: &str = "obt.";

/// Such as `obt.ord_….1799159591.…`. The last part shows that we made it, so nothing of it is
/// stored. The same order and end always make the same ticket.
pub fn ticket(root: &RootKey, order: &Id<Order>, ends_at: Timestamp) -> Secret {
    let about = format!("{order}.{}", ends_at.as_second());
    let mark = root.mark_text(Purpose::BoxTicket, &about);
    Secret::new(format!("{TICKET}{about}.{mark}"))
}

/// The order of a ticket that we made and that is still good.
pub fn read_ticket(root: &RootKey, text: &str, now: Timestamp) -> Option<Id<Order>> {
    let mut parts = text.strip_prefix(TICKET)?.split('.');
    let order = parts.next()?.parse().ok()?;
    let ends_at = Timestamp::from_second(parts.next()?.parse().ok()?).ok()?;
    let ours = ticket(root, &order, ends_at);
    let is_good = ends_at > now && same(ours.reveal().as_bytes(), text.as_bytes());
    is_good.then_some(order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use jiff::SignedDuration;

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    #[test]
    fn a_ticket_opens_its_order_until_its_end() {
        let now = Timestamp::UNIX_EPOCH;
        let ends_at = now + SignedDuration::from_mins(30);
        let order = Id::example(1);
        let made = ticket(&root(1), &order, ends_at);
        let text = made.reveal();
        assert_eq!(read_ticket(&root(1), text, now), Some(order.clone()));
        assert_eq!(read_ticket(&root(1), text, ends_at), None);
        assert_eq!(read_ticket(&root(2), text, now), None);
        let other: Id<Order> = Id::example(2);
        let swapped = text.replace(order.as_str(), other.as_str());
        assert_eq!(read_ticket(&root(1), &swapped, now), None);
        for wrong in ["", "obt.", "obt.x.1.y", &text[4..], &format!("{text}x")] {
            assert_eq!(read_ticket(&root(1), wrong, now), None, "{wrong}");
        }
    }
}
