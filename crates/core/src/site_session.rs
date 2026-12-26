//! The sign-in of a visitor on a website of the studio. The page has a token that any script on it
//! can read, so it opens little and ends soon. The browser may keep a cookie that no script reads,
//! which brings the next token.

use jiff::{SignedDuration, Timestamp};

use crate::id::{Id, Site, SiteSession};
use crate::keys::{Purpose, RootKey, same};
use crate::secret::Secret;
use crate::sign_in::after;

/// Of a token that can be renewed.
pub const TOKEN_LASTS: SignedDuration = SignedDuration::from_hours(1);
/// Where the browser would not keep the cookie: the whole sign-in, with its one token.
pub const DAY_LASTS: SignedDuration = SignedDuration::from_hours(12);
/// Without use.
pub const RENEWED_FOR: SignedDuration = SignedDuration::from_hours(30 * 24);
/// The cookie before still brings a token for so long, for a second tab.
pub const COOKIE_BEFORE: SignedDuration = SignedDuration::from_mins(1);
/// From the button on our page to the call of the website.
pub const GRANT_LASTS: SignedDuration = SignedDuration::from_mins(2);

const TOKEN: &str = "ost.";

/// Which sign-in it is, and where it counts.
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    pub session: &'a Id<SiteSession>,
    pub site: &'a Id<Site>,
    pub origin: &'a str,
}

/// Such as `ost.sis_….1799159591.…`. The last part shows that we made it for this place and this
/// end, so nothing of it is stored.
pub fn token(root: &RootKey, place: Place<'_>, ends_at: Timestamp) -> Secret {
    let Place {
        session,
        site,
        origin,
    } = place;
    let end = ends_at.as_second();
    let mark = root.mark_text(
        Purpose::SiteToken,
        &format!("{session} {end} {site} {origin}"),
    );
    Secret::new(format!("{TOKEN}{session}.{end}.{mark}"))
}

/// What a token says of itself. Only [`is_good`] tells whether it is true.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub session: Id<SiteSession>,
    pub ends_at: Timestamp,
}

pub fn read_token(text: &str) -> Option<Said> {
    let mut parts = text.strip_prefix(TOKEN)?.split('.');
    let session = parts.next()?.parse().ok()?;
    let ends_at = Timestamp::from_second(parts.next()?.parse().ok()?).ok()?;
    Some(Said { session, ends_at })
}

pub fn is_good(
    root: &RootKey,
    text: &str,
    (place, ends_at): (Place<'_>, Timestamp),
    now: Timestamp,
) -> bool {
    let ours = token(root, place, ends_at);
    ends_at > now && same(ours.reveal().as_bytes(), text.as_bytes())
}

/// The cookie, such as `sis_….3.…`.
pub fn renewal(root: &RootKey, session: &Id<SiteSession>, number: u32) -> Secret {
    let about = format!("{session}.{number}");
    let mark = root.mark_text(Purpose::SiteRenewal, &about);
    Secret::new(format!("{about}.{mark}"))
}

/// The session and the number of a cookie that we made.
pub fn read_renewal(root: &RootKey, text: &str) -> Option<(Id<SiteSession>, u32)> {
    let mut parts = text.split('.');
    let session = parts.next()?.parse().ok()?;
    let number = parts.next()?.parse().ok()?;
    let ours = renewal(root, &session, number);
    same(ours.reveal().as_bytes(), text.as_bytes()).then_some((session, number))
}

/// What a cookie brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renews {
    /// A token and the next cookie, with this number.
    With(u32),
    /// A token. The cookie is with another tab already.
    TokenOnly,
    /// Someone has an older one, so one of the two is a thief.
    Stolen,
}

pub fn renews(
    brought: u32,
    (newest, renewed_at): (u32, Option<Timestamp>),
    now: Timestamp,
) -> Renews {
    if brought == newest {
        return Renews::With(newest.saturating_add(1));
    }
    let is_before = brought.checked_add(1) == Some(newest);
    if is_before && renewed_at.is_some_and(|at| now < after(at, COOKIE_BEFORE)) {
        Renews::TokenOnly
    } else {
        Renews::Stolen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    #[test]
    fn a_token_is_good_at_one_place_until_its_end() {
        let (session, other) = (Id::example(1), Id::example(2));
        let (site, other_site) = (Id::example(1), Id::example(2));
        let origin = "https://www.example.com";
        let here = Place {
            session: &session,
            site: &site,
            origin,
        };
        let ends_at = after(NOW, TOKEN_LASTS);
        let made = token(&root(1), here, ends_at);
        let text = made.reveal();
        let said = read_token(text).unwrap();
        assert_eq!(
            said,
            Said {
                session: session.clone(),
                ends_at
            }
        );
        assert!(is_good(&root(1), text, (here, ends_at), NOW));
        assert!(!is_good(&root(1), text, (here, ends_at), ends_at));
        assert!(!is_good(&root(2), text, (here, ends_at), NOW));
        let later = after(ends_at, TOKEN_LASTS);
        assert!(!is_good(&root(1), text, (here, later), NOW));
        for elsewhere in [
            Place {
                session: &other,
                ..here
            },
            Place {
                site: &other_site,
                ..here
            },
            Place {
                origin: "https://example.com",
                ..here
            },
        ] {
            assert!(!is_good(&root(1), text, (elsewhere, ends_at), NOW));
        }
        for odd in ["", "ost.", "ost.sis_1.2.3", &text[4..]] {
            assert_eq!(read_token(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_cookie_is_ours_or_nothing() {
        let session = Id::example(1);
        let made = renewal(&root(1), &session, 3);
        assert_eq!(
            read_renewal(&root(1), made.reveal()),
            Some((session.clone(), 3))
        );
        assert_eq!(read_renewal(&root(2), made.reveal()), None);
        let forged = made.reveal().replacen(".3.", ".4.", 1);
        assert_eq!(read_renewal(&root(1), &forged), None);
    }

    #[test]
    fn the_cookie_before_helps_a_second_tab_for_a_minute() {
        let soon = after(NOW, SignedDuration::from_secs(59));
        let late = after(NOW, COOKIE_BEFORE);
        let with = |brought, now| renews(brought, (3, Some(NOW)), now);
        assert_eq!(with(3, late), Renews::With(4));
        assert_eq!(with(2, soon), Renews::TokenOnly);
        assert_eq!(with(2, late), Renews::Stolen);
        assert_eq!(with(1, soon), Renews::Stolen);
        assert_eq!(with(4, soon), Renews::Stolen);
        assert_eq!(renews(1, (1, None), late), Renews::With(2));
    }
}
