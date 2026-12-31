//! The key of a website's own server. It opens the rules of the flags. It says that the server is the
//! studio's, so that our limits count the visitors behind it, and not all of them as one. And it is
//! the secret with which a website signs people in by `OpenID` Connect: it turns a code into tokens.

use jiff::Timestamp;

use crate::id::{Id, Site, SiteKey};
use crate::keys::{Purpose, RootKey, same};
use crate::secret::Secret;

const KEY: &str = "osk.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyFacts {
    pub id: Id<SiteKey>,
    pub site: Id<Site>,
    pub ends_at: Timestamp,
}

/// Such as `osk.sik_….sit_….1799159591.…`. The last part shows that we made it, so whoever stands
/// before the database can tell too.
pub fn site_key(root: &RootKey, facts: &KeyFacts) -> Secret {
    let KeyFacts { id, site, ends_at } = facts;
    let about = format!("{id}.{site}.{}", ends_at.as_second());
    let mark = root.mark_text(Purpose::SiteKey, &about);
    Secret::new(format!("{KEY}{about}.{mark}"))
}

/// What a key that we made says, until its end. Whether it was ended before, only the database
/// knows.
pub fn read_site_key(root: &RootKey, text: &str, now: Timestamp) -> Option<KeyFacts> {
    let mut parts = text.strip_prefix(KEY)?.split('.');
    let facts = KeyFacts {
        id: parts.next()?.parse().ok()?,
        site: parts.next()?.parse().ok()?,
        ends_at: Timestamp::from_second(parts.next()?.parse().ok()?).ok()?,
    };
    let ours = site_key(root, &facts);
    let is_good = facts.ends_at > now && same(ours.reveal().as_bytes(), text.as_bytes());
    is_good.then_some(facts)
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    use super::*;

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    #[test]
    fn only_a_key_that_we_made_counts_and_only_until_its_end() {
        let facts = KeyFacts {
            id: Id::example(1),
            site: Id::example(2),
            ends_at: Timestamp::from_second(1_000).unwrap(),
        };
        let key = site_key(&root(1), &facts);
        let before = Timestamp::from_second(999).unwrap();
        let read = |root: &RootKey, text: &str, now| read_site_key(root, text, now);
        assert_eq!(read(&root(1), key.reveal(), before), Some(facts.clone()));
        assert_eq!(read(&root(1), key.reveal(), facts.ends_at), None);
        assert_eq!(read(&root(2), key.reveal(), before), None);
        for (from, to) in [(".1000.", ".9000."), ("osk.", "ost."), ("sit_", "sis_")] {
            let changed = key.reveal().replacen(from, to, 1);
            assert_eq!(read(&root(1), &changed, before), None, "{to}");
        }
        assert_eq!(read(&root(1), &format!("{}.x", key.reveal()), before), None);
    }
}
