//! The studio's own websites: which web addresses may speak for one.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::agent::is_public_name;

/// One line for each ending under which anyone can have a name.
const ENDINGS: &str = include_str!("public_suffixes.txt");

/// Addresses where the pages of many people stand side by side, and what is under them. A page
/// there could be anybody's, such as one in the HTML box of a site builder or in a storage bucket.
/// The other shared addresses are in [`ENDINGS`]. No such list is ever whole, so the owner is told
/// what listing an address means.
const SHARED: [&str; 30] = [
    "archive.org",
    "backblazeb2.com",
    "cdn.shopify.com",
    "cdpn.io",
    "codepen.io",
    "dweb.link",
    "filesusr.com",
    "firebasestorage.googleapis.com",
    "githack.com",
    "googleusercontent.com",
    "htmlpreview.github.io",
    "ipfs.io",
    "jsbin.com",
    "jsdelivr.net",
    "jsfiddle.net",
    "jshell.net",
    "oraclecloud.com",
    "parastorage.com",
    "plnkr.co",
    "script.google.com",
    "sites.google.com",
    "static1.squarespace.com",
    "storage.cloud.google.com",
    "storage.googleapis.com",
    "unpkg.com",
    "usrfiles.com",
    "wasabisys.com",
    "wix.com",
    "wixstatic.com",
    "wsimg.com",
];

/// Last parts of names that only one network knows, or that no browser opens over the usual net.
const NOT_PUBLIC: [&str; 7] = ["arpa", "corp", "home", "invalid", "lan", "onion", "test"];

const LONGEST_HOST: usize = 253;

/// Where a page comes from, as a browser says it: `https://www.example.com`. Only one that belongs
/// to somebody alone can be read from what a person typed. What was kept is taken as it is until
/// someone changes the website: by then a newer list may say that its address is shared, and it has
/// to go.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Origin(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAnOrigin {
    /// It has no `https`, more than an address, or a name that only one network knows.
    WrongForm,
    /// Many people have pages there.
    Shared,
}

impl fmt::Display for NotAnOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongForm => "a web address is like https://www.example.com",
            Self::Shared => "pages of many people stand at this address",
        })
    }
}

impl std::error::Error for NotAnOrigin {}

impl FromStr for Origin {
    type Err = NotAnOrigin;

    /// Takes what a person copies from the browser: in capitals, or with a slash at the end.
    fn from_str(text: &str) -> Result<Self, NotAnOrigin> {
        let text = text.trim().to_ascii_lowercase();
        let rest = text
            .strip_prefix("https://")
            .ok_or(NotAnOrigin::WrongForm)?;
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        let (host, port) = rest.split_once(':').unwrap_or((rest, "443"));
        let good_port =
            port.parse::<u16>().is_ok_and(|number| number > 0) && !port.starts_with(['0', '+']);
        if host.len() > LONGEST_HOST || !is_public(host) || !good_port {
            return Err(NotAnOrigin::WrongForm);
        }
        if is_shared(host) {
            return Err(NotAnOrigin::Shared);
        }
        // A browser leaves the usual port away.
        let port = Some(port).filter(|port| *port != "443");
        let port = port.map(|port| format!(":{port}")).unwrap_or_default();
        Ok(Self(format!("https://{host}{port}")))
    }
}

impl Origin {
    /// A page on somebody's own computer, such as `http://localhost:3000`. Only a try-out studio may
    /// take one, because on every computer it is somebody else's.
    pub fn on_own_computer(origin: &str) -> Option<Self> {
        let rest = origin.strip_prefix("http://")?;
        let (host, port) = rest.split_once(':').unwrap_or((rest, "80"));
        let is_own = ["localhost", "127.0.0.1", "[::1]"].contains(&host);
        let is_port = port.parse::<u16>().is_ok_and(|port| port > 0);
        (is_own && is_port).then(|| Self(origin.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether a browser counts both as one site, so that a cookie of one goes along when a page of
    /// the other calls it.
    pub fn is_one_site_with(&self, other: &str) -> bool {
        let own = host_of(&self.0).and_then(owned_name);
        own.is_some() && own == host_of(other).and_then(owned_name)
    }
}

/// An address on the open net that this instance calls by itself. Whoever knows it can often do the
/// same, so it is not printed. It has no `?`, and no port of its own.
#[derive(Clone, PartialEq, Eq)]
pub struct CalledAddress(String);

impl fmt::Debug for CalledAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CalledAddress(..)")
    }
}

const LONGEST_ADDRESS: usize = 500;

impl FromStr for CalledAddress {
    type Err = NotAnOrigin;

    fn from_str(text: &str) -> Result<Self, NotAnOrigin> {
        let text = text.trim();
        let rest = text
            .strip_prefix("https://")
            .ok_or(NotAnOrigin::WrongForm)?;
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let is_plain = |byte: u8| byte.is_ascii_graphic() && !b"?#\\@".contains(&byte);
        let fits = text.len() <= LONGEST_ADDRESS && host.len() <= LONGEST_HOST;
        if !fits || !is_public(&host.to_ascii_lowercase()) || !path.bytes().all(is_plain) {
            return Err(NotAnOrigin::WrongForm);
        }
        Ok(Self(text.to_owned()))
    }
}

impl CalledAddress {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What may be shown of it.
    pub fn host(&self) -> &str {
        host_of(&self.0).unwrap_or_default()
    }
}

/// Where a whole address leads, as a browser says it. Only for comparing: it is not checked.
pub fn origin_of(address: &str) -> Option<&str> {
    const START: &str = "https://";
    let rest = address.strip_prefix(START)?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    address.get(..START.len().checked_add(end)?)
}

fn host_of(origin: &str) -> Option<&str> {
    let rest = origin.strip_prefix("https://")?;
    rest.split([':', '/']).next()
}

fn is_public(host: &str) -> bool {
    let is_label = |label: &str| !label.starts_with('-') && !label.ends_with('-');
    let last = host.rsplit('.').next().unwrap_or_default();
    is_public_name(host) && !NOT_PUBLIC.contains(&last) && host.split('.').all(is_label)
}

fn is_shared(host: &str) -> bool {
    let mut shared = SHARED.iter();
    shared.any(|name| ends_with_name(host, name)) || owned_name(host).is_none()
}

/// The part of a name that someone alone can have: `example.co.uk` of `www.example.co.uk`. `None`
/// for an ending itself.
fn owned_name(host: &str) -> Option<&str> {
    let mut longest = host.rsplit('.').next().map_or(0, str::len);
    for rule in ENDINGS.lines().filter(|line| !line.starts_with('#')) {
        if let Some(name) = rule.strip_prefix('!') {
            // Someone has this name, although all others beside it are endings.
            if ends_with_name(host, name) {
                return Some(name);
            }
        } else if let Some(ending) = ending_by(rule, host) {
            longest = longest.max(ending);
        }
    }
    let start = host.len().checked_sub(longest)?.checked_sub(1)?;
    let before = host.get(..start)?;
    let from = before.rfind('.').map_or(0, |dot| dot.saturating_add(1));
    host.get(from..)
}

/// How long the ending of the name is by this rule, if the rule is about it.
fn ending_by(rule: &str, host: &str) -> Option<usize> {
    let Some(rest) = rule.strip_prefix("*.") else {
        return ends_with_name(host, rule).then_some(rule.len());
    };
    // One more part, whichever it is.
    let before = host.strip_suffix(rest)?.strip_suffix('.')?;
    let from = before.rfind('.').map_or(0, |dot| dot.saturating_add(1));
    host.len().checked_sub(from)
}

fn ends_with_name(host: &str, name: &str) -> bool {
    let start = host.strip_suffix(name);
    start.is_some_and(|start| start.is_empty() || start.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<String, NotAnOrigin> {
        text.parse().map(|origin: Origin| origin.0)
    }

    #[test]
    fn reads_what_a_person_copies() {
        for (typed, expected) in [
            ("https://www.example.com", "https://www.example.com"),
            (" HTTPS://Www.Example.com/ ", "https://www.example.com"),
            ("https://example.com:443", "https://example.com"),
            ("https://example.com:8443", "https://example.com:8443"),
            (
                "https://xn--estudio-9za.example",
                "https://xn--estudio-9za.example",
            ),
            ("https://harbour.wixsite.com", "https://harbour.wixsite.com"),
            ("https://harbour.github.io", "https://harbour.github.io"),
        ] {
            assert_eq!(read(typed).as_deref(), Ok(expected), "{typed}");
        }
    }

    #[test]
    fn we_call_only_what_is_on_the_open_net() {
        let good = "https://api.example.com/hooks/A1-b2";
        let address: CalledAddress = format!(" {good} ").parse().unwrap();
        assert_eq!(
            (address.as_str(), address.host()),
            (good, "api.example.com")
        );
        assert!(!format!("{address:?}").contains("hooks"));
        for bad in [
            "",
            "http://api.example.com/hooks",
            "https://10.0.0.1/hooks",
            "https://localhost/hooks",
            "https://build.internal/hooks",
            "https://api.example.com:8080/hooks",
            "https://ana@api.example.com/hooks",
            "https://api.example.com/hooks?key=1",
            "https://api.example.com/ho oks",
            "https://api.example.com\\@evil.example/",
        ] {
            assert!(bad.parse::<CalledAddress>().is_err(), "{bad}");
        }
    }

    #[test]
    fn a_try_out_takes_pages_on_this_computer() {
        for good in [
            "http://localhost",
            "http://localhost:3000",
            "http://127.0.0.1:8080",
        ] {
            assert_eq!(Origin::on_own_computer(good).unwrap().as_str(), good);
        }
        for other in [
            "https://www.example.com",
            "http://localhost.example.com",
            "http://localhost:3000/page",
            "http://localhost:",
            "http://192.168.0.1:3000",
            "null",
        ] {
            assert_eq!(Origin::on_own_computer(other), None, "{other}");
        }
    }

    #[test]
    fn refuses_what_is_no_whole_public_address() {
        for typed in [
            "",
            "null",
            "*",
            "www.example.com",
            "http://www.example.com",
            "https://",
            "https://*.example.com",
            "https://www.example.com/page",
            "https://www.example.com?a=b",
            "https://www.example.com#a",
            "https://www.example.com//",
            "https://ana@example.com",
            "https://example.com:",
            "https://example.com:0",
            "https://example.com:0443",
            "https://example.com:+443",
            "https://example.com:70000",
            "https://example.com:1:2",
            "https://localhost",
            "https://127.0.0.1",
            "https://[::1]",
            "https://studio.local",
            "https://router.home",
            "https://studio.test",
            "https://-a.example.com",
            "https://a-.example.com",
            "https://estudioñ.example",
            "https://a..example",
            "https://example.com.",
        ] {
            assert_eq!(read(typed), Err(NotAnOrigin::WrongForm), "{typed}");
        }
        let long = format!("https://{}example.com", "a.".repeat(130));
        assert_eq!(read(&long), Err(NotAnOrigin::WrongForm));
    }

    #[test]
    fn refuses_where_anyones_page_may_stand() {
        for typed in [
            "https://wixsite.com",
            "https://github.io",
            "https://co.uk",
            "https://www-harbour-com.filesusr.com",
            "https://filesusr.com",
            "https://editor.wix.com",
            "https://something.ck",
            "https://storage.googleapis.com",
            "https://f000.backblazeb2.com",
            "https://raw.githack.com",
            "https://web.archive.org",
        ] {
            assert_eq!(read(typed), Err(NotAnOrigin::Shared), "{typed}");
        }
        // The name only ends in the same letters.
        assert!(read("https://notfilesusr.com").is_ok());
    }

    #[test]
    fn knows_what_a_browser_counts_as_one_site() {
        let one = |a: &str, b| a.parse::<Origin>().unwrap().is_one_site_with(b);
        for (a, b) in [
            ("https://www.example.com", "https://book.example.com"),
            ("https://example.com", "https://book.example.com"),
            (
                "https://www.example.co.uk",
                "https://book.example.co.uk:8443",
            ),
            ("https://www.ck", "https://book.www.ck"),
            ("https://a.b.city.kobe.jp", "https://city.kobe.jp"),
        ] {
            assert!(one(a, b), "{a} {b}");
        }
        for (a, b) in [
            ("https://www.example.com", "https://book.example.org"),
            ("https://one.wixsite.com", "https://two.wixsite.com"),
            ("https://one.co.uk", "https://two.co.uk"),
            ("https://a.b.kobe.jp", "https://a.c.kobe.jp"),
            ("https://www.example.com", "http://book.example.com"),
            ("https://www.example.com", "http://127.0.0.1:8787"),
            ("https://www.example.com", ""),
        ] {
            assert!(!one(a, b), "{a} {b}");
        }
    }

    #[test]
    fn finds_where_an_address_leads() {
        let site = Some("https://www.example.com");
        for address in [
            "https://www.example.com",
            "https://www.example.com/book?a=b",
            "https://www.example.com?a=/b",
        ] {
            assert_eq!(origin_of(address), site, "{address}");
        }
        for address in [
            "http://www.example.com/",
            "//www.example.com/",
            "https://www.example.com@elsewhere.example/",
            "https://www.example.com\\@elsewhere.example/",
            "https://www.example.com.elsewhere.example/",
            "https://WWW.example.com/",
            "",
        ] {
            assert_ne!(origin_of(address), site, "{address}");
        }
    }

    #[test]
    fn the_list_is_there_and_written_as_the_rules_read_it() {
        let rules: Vec<_> = ENDINGS
            .lines()
            .filter(|line| !line.starts_with('#'))
            .collect();
        assert!(rules.len() > 9_000);
        let letters = |byte: u8| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        };
        let fits = |rule: &str| {
            let name = rule.strip_prefix("*.").or(rule.strip_prefix('!'));
            let mut parts = name.unwrap_or(rule).split('.');
            parts.all(|part| !part.is_empty() && part.bytes().all(letters))
        };
        let odd: Vec<_> = rules.iter().filter(|rule| !fits(rule)).collect();
        assert!(odd.is_empty(), "{odd:?}");
    }
}
