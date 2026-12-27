//! Programs that act for a person: who they are, and where they may send the person back to. The
//! rules of OAuth 2.1 that need no database.

use jiff::SignedDuration;

use crate::keys::same;
use crate::outside::code_challenge;

/// From the person's yes to the program's first call.
pub const AUTH_CODE_LASTS: SignedDuration = SignedDuration::from_mins(2);
/// The same when the person carries the code over by hand.
pub const SHOWN_CODE_LASTS: SignedDuration = SignedDuration::from_mins(10);
pub const ACCESS_LASTS: SignedDuration = SignedDuration::from_hours(1);
/// If an answer is lost, the program asks once more with the token it had.
pub const REFRESH_AGAIN: SignedDuration = SignedDuration::from_mins(1);
/// The longest that a person can let a program act for them.
pub const LONGEST_DAYS: u16 = 365;

/// The page of ours that shows a code, for a program that runs where there is no browser.
pub const CODE_PAGE: &str = "/oauth/code";
/// Our own command line tool. Every instance knows it, so that nobody has to write it down first.
/// Any program can use this name, so it gives no right by itself.
pub const COMMAND_LINE: &str = "openmind-cli";

const LONGEST_ADDRESS: usize = 500;
/// The length of a SHA-256 in base64url.
const CHALLENGE: usize = 43;

/// What a program says about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The address of its description, or the id it has here.
    pub id: String,
    pub name: String,
    pub returns: Vec<String>,
}

/// A program that comes with Openmind.
pub fn built_in(id: &str, origin: &str) -> Option<Program> {
    (id == COMMAND_LINE).then(|| Program {
        id: COMMAND_LINE.to_owned(),
        name: "Openmind command line".to_owned(),
        returns: vec![
            "http://127.0.0.1/back".to_owned(),
            format!("{origin}{CODE_PAGE}"),
        ],
    })
}

/// Where a person goes after the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnsTo<'a> {
    Site(&'a str),
    /// A program that listens on the person's own machine.
    ThisComputer,
    /// An app that opens addresses of its own kind, such as `editor://`.
    App(&'a str),
}

fn is_plain(address: &str) -> bool {
    address.len() <= LONGEST_ADDRESS
        && address.bytes().all(|byte| byte.is_ascii_graphic())
        && !address.contains(['\\', '#'])
}

/// The host, with its port, and the rest.
fn parts<'a>(address: &'a str, scheme: &str) -> Option<(&'a str, &'a str)> {
    let rest = address.strip_prefix(scheme)?;
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (host, path) = rest.split_at_checked(end)?;
    (!host.is_empty() && !host.contains('@')).then_some((host, path))
}

/// A name such as `assistant.example`, not a number, nor one that only a network inside knows.
pub(crate) fn is_public_name(host: &str) -> bool {
    let is_label = |label: &str| {
        let letters = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
        !label.is_empty() && label.bytes().all(letters)
    };
    let last = host
        .rsplit_once('.')
        .map(|(_, last)| last.to_ascii_lowercase());
    last.is_some_and(|last| {
        // The last part of a number address is a number.
        last.starts_with(|first: char| first.is_ascii_alphabetic())
            && !["local", "internal", "localhost"].contains(&last.as_str())
            && host.split('.').all(is_label)
    })
}

/// The host of an address at which a program may describe itself. We fetch what stands there, so
/// it must be a page of a public site, never something inside a network.
pub fn site_of_program(address: &str) -> Option<&str> {
    let (host, path) = parts(address, "https://")?;
    let is_page = path.len() > 1
        && !path.contains('?')
        && !path.split('/').any(|step| step == "." || step == "..");
    (is_plain(address) && is_page && is_public_name(host)).then_some(host)
}

/// Where an address leads. `None` for one that a person must never be sent to.
pub fn returns_to(address: &str) -> Option<ReturnsTo<'_>> {
    if !is_plain(address) {
        return None;
    }
    if let Some((host, _)) = parts(address, "https://") {
        return Some(ReturnsTo::Site(host));
    }
    if on_this_computer(address).is_some() {
        return Some(ReturnsTo::ThisComputer);
    }
    let (scheme, _) = address.split_once(':')?;
    // A browser would show or run what stands in these, or they are read above.
    let is_ours = [
        "http",
        "https",
        "ws",
        "wss",
        "ftp",
        "file",
        "filesystem",
        "blob",
        "data",
        "about",
        "javascript",
        "vbscript",
        "view-source",
    ]
    .contains(&scheme.to_ascii_lowercase().as_str());
    let is_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    (is_scheme && !is_ours).then_some(ReturnsTo::App(scheme))
}

/// Its host without the port, and the rest.
fn on_this_computer(address: &str) -> Option<(&str, &str)> {
    let (host, path) = parts(address, "http://")?;
    let port_at = host.rfind(':').filter(|_| !host.ends_with(']'));
    let (name, port) = host.split_at_checked(port_at.unwrap_or(host.len()))?;
    let digits = port.trim_start_matches(':');
    let known = ["127.0.0.1", "[::1]", "localhost"].contains(&name);
    (known && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some((name, path))
}

/// Exactly an address the program named. Only the port of a program on this computer may differ,
/// because it takes the one that is free.
pub fn may_return(named: &[String], asked: &str) -> bool {
    named.iter().any(|named| {
        let here = on_this_computer(asked);
        named == asked || (here.is_some() && on_this_computer(named) == here)
    })
}

pub fn is_challenge(text: &str) -> bool {
    let safe = |byte: u8| byte.is_ascii_alphanumeric() || b"-_".contains(&byte);
    text.len() == CHALLENGE && text.bytes().all(safe)
}

/// Whether this is the program that began (RFC 7636).
pub fn began_it(verifier: &str, challenge: &str) -> bool {
    (43..=128).contains(&verifier.len())
        && same(code_challenge(verifier).as_bytes(), challenge.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_describes_itself_on_a_public_site() {
        let good = "https://assistant.example/oauth/client.json";
        assert_eq!(site_of_program(good), Some("assistant.example"));
        for bad in [
            "http://assistant.example/client.json",
            "https://assistant.example",
            "https://assistant.example/",
            "https://assistant.example/a?b=c",
            "https://assistant.example/a/../b",
            "https://assistant.example/a#b",
            "https://me@assistant.example/a",
            "https://assistant.example:8443/a",
            "https://localhost/a",
            "https://192.0.2.1/a",
            "https://[::1]/a",
            "https://printer.local/a",
            "https://metadata.google.INTERNAL/a",
            "https://a..example/a",
            "https://assistant.example/a b",
        ] {
            assert_eq!(site_of_program(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_person_is_sent_only_where_no_script_runs() {
        for (address, expected) in [
            (
                "https://assistant.example/back?a=1",
                Some(ReturnsTo::Site("assistant.example")),
            ),
            ("http://127.0.0.1:4711/back", Some(ReturnsTo::ThisComputer)),
            ("http://[::1]/back", Some(ReturnsTo::ThisComputer)),
            ("editor://signed-in", Some(ReturnsTo::App("editor"))),
            (
                "com.example.app:/back",
                Some(ReturnsTo::App("com.example.app")),
            ),
            ("http://assistant.example/back", None),
            ("http://127.0.0.1.assistant.example/back", None),
            ("http://localhost:80@assistant.example/", None),
            ("https://assistant.example/#here", None),
            ("javascript://%0aalert(1)", None),
            ("JavaScript:alert(1)", None),
            ("data:text/html,hello", None),
            ("back", None),
        ] {
            assert_eq!(returns_to(address), expected, "{address}");
        }
    }

    #[test]
    fn only_the_port_of_this_computer_may_differ() {
        let named = [
            "https://assistant.example/back".to_owned(),
            "http://127.0.0.1/back".to_owned(),
        ];
        assert!(may_return(&named, "https://assistant.example/back"));
        assert!(may_return(&named, "http://127.0.0.1:4711/back"));
        for other in [
            "https://assistant.example/back/",
            "https://assistant.example:8443/back",
            "http://127.0.0.1:4711/other",
            "http://localhost:4711/back",
        ] {
            assert!(!may_return(&named, other), "{other}");
        }
    }

    #[test]
    fn our_command_line_tool_returns_to_this_computer_or_to_our_own_page() {
        let origin = "https://studio.example";
        let tool = built_in(COMMAND_LINE, origin).unwrap();
        assert!(may_return(&tool.returns, "http://127.0.0.1:4711/back"));
        assert!(may_return(
            &tool.returns,
            "https://studio.example/oauth/code"
        ));
        assert!(!may_return(
            &tool.returns,
            "https://another.example/oauth/code"
        ));
        assert_eq!(built_in("openmind", origin), None);
    }

    #[test]
    fn the_program_shows_that_it_began() {
        // From RFC 7636, appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert!(is_challenge(challenge));
        assert!(began_it(verifier, challenge));
        assert!(!began_it(&verifier.replace('d', "e"), challenge));
        assert!(!began_it("short", &code_challenge("short")));
        assert!(!is_challenge("plain"));
    }
}
