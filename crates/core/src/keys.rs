//! The keys of an instance. All of them come from one root secret, each for one purpose, so a key
//! made for one thing opens nothing else.

use std::fmt;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::secret::Secret;

const ROOT_BYTES: usize = 32;
/// Written before each sealed value. A second root key will be number 2.
const KEY_NUMBER: &str = "1";
pub const NONCE_BYTES: usize = 24;

/// What a key is for. The text never changes, or what was made with the key is lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Seals the code of a gift card, so that the buyer can see it again.
    GiftCard,
    /// Finds a gift card by its code. One of an old system can be short enough to guess.
    GiftCode,
    /// Finds an address without storing it.
    AddressHash,
    SetUpCode,
    SignInCode,
    /// Seals the address that a sign-in code goes to.
    SignInAddress,
    AuthenticatorSecret,
    RecoveryCode,
    /// The PIN with which someone comes in at the front desk.
    DeskPin,
    PasskeyChallenge,
    /// Our own password at another service.
    ServiceSecret,
    /// A variable or secret that was set in the app.
    Variable,
    OutsideNonce,
    OutsideVerifier,
    /// Shows that the browser that comes back is the one that left.
    OutsideBrowser,
    /// What a request asked for, which may hold a password.
    Request,
    /// What a set of changes would do, as a person saw it.
    Preview,
    /// Lets a program ask for its next access token.
    AgentRefresh,
    /// Counts the failed second steps of a person.
    SecondStep,
    /// Whole backups.
    Backup,
    /// The files of the ledger that is kept with another company.
    Ledger,
    /// The files that a studio brings from its old system.
    ImportFile,
    /// Which version of a test a visitor sees.
    ExperimentDraw,
    /// Which variation of a flag someone gets.
    FlagDraw,
    /// Who was counted in a test of a flag, without naming them.
    FlagUnit,
    /// Where a client lives.
    HomeAddress,
    /// What a client answered in a form.
    FormAnswers,
    /// The pages of a form that was signed on paper.
    FormPage,
    /// An address that was removed, for one last notice.
    OldAddress,
    /// Shows that a link to the page behind an email is ours.
    AutoEmailPage,
    /// Shows that the address of a picture in an email is ours.
    EmailPicture,
    /// Shows that a link to stop marketing emails is ours.
    StopMarketing,
    /// What a page of the studio's website sends for a visitor who is signed in there.
    SiteToken,
    /// What the browser brings to get the next one.
    SiteRenewal,
    /// Shows that a website's own server sends a request.
    SiteKey,
    /// Opens the payment box for one order.
    BoxTicket,
    /// Counts the declined cards of a network without storing its address.
    NetworkHash,
    /// Lets a saved card pay one order.
    CardCode,
    /// Where the build of a website is started.
    SiteBuild,
    /// Shows that an address where answers to texts arrive is ours.
    IncomingTexts,
    /// Signs what we tell a server of the studio's.
    Webhook,
    /// Shows that a link to a webinar or a meeting is ours.
    LiveLink,
    /// Seals the address of someone whom the host of a meeting invites.
    LiveInvite,
    /// What the server of a website brings to get the next token of a visitor.
    OpenIdRefresh,
    /// Tells a root key apart from another, without giving anything of it away.
    RootKeyName,
    /// Marks a request that another instance passed on.
    PassedOn,
    /// Seals the claim of a move on the new side.
    MoveClaim,
    /// The code of the test email that a move sends.
    MoveEmailCode,
    /// Shows the other side of a move that both have the same root key.
    MoveOther,
    /// Keyed hashes of what an erased client had, so another system cannot bring them back.
    Erased,
}

impl Purpose {
    fn text(self) -> &'static str {
        match self {
            Self::GiftCard => "gift card",
            Self::GiftCode => "gift code",
            Self::AddressHash => "address hash",
            Self::SetUpCode => "set-up code",
            Self::SignInCode => "sign-in code",
            Self::SignInAddress => "sign-in address",
            Self::AuthenticatorSecret => "authenticator secret",
            Self::Request => "request",
            Self::Preview => "preview",
            Self::LiveLink => "live link",
            Self::LiveInvite => "live invite",
            Self::ServiceSecret => "service secret",
            Self::Variable => "variable",
            Self::OutsideNonce => "outside nonce",
            Self::OutsideVerifier => "outside verifier",
            Self::OutsideBrowser => "outside browser",
            Self::PasskeyChallenge => "passkey challenge",
            Self::RecoveryCode => "recovery code",
            Self::DeskPin => "desk pin",
            Self::AgentRefresh => "agent refresh",
            Self::SecondStep => "second step",
            Self::Backup => "backup",
            Self::Ledger => "ledger",
            Self::ImportFile => "import file",
            Self::ExperimentDraw => "experiment draw",
            Self::FlagDraw => "flag draw",
            Self::FlagUnit => "flag unit",
            Self::HomeAddress => "home address",
            Self::FormAnswers => "form answers",
            Self::FormPage => "form page",
            Self::OldAddress => "old address",
            Self::AutoEmailPage => "auto email page",
            Self::EmailPicture => "email picture",
            Self::StopMarketing => "stop marketing",
            Self::SiteToken => "site token",
            Self::SiteRenewal => "site renewal",
            Self::SiteKey => "site key",
            Self::BoxTicket => "box ticket",
            Self::NetworkHash => "network hash",
            Self::CardCode => "card code",
            Self::SiteBuild => "site build",
            Self::IncomingTexts => "incoming texts",
            Self::Webhook => "webhook",
            Self::OpenIdRefresh => "openid refresh",
            Self::RootKeyName => "name of the root key",
            Self::PassedOn => "passed on",
            Self::MoveClaim => "move claim",
            Self::MoveEmailCode => "move email code",
            Self::MoveOther => "move other",
            Self::Erased => "erased",
        }
    }
}

/// The 256-bit secret made when the instance was installed.
#[derive(Clone)]
pub struct RootKey(Zeroizing<[u8; ROOT_BYTES]>);

impl fmt::Debug for RootKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RootKey(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAKey;

/// The value was sealed for another purpose, with another key, or was changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CannotOpen;

impl RootKey {
    /// Reads 32 bytes written in base64url.
    pub fn read(text: &str) -> Result<Self, NotAKey> {
        let bytes = Zeroizing::new(URL_SAFE_NO_PAD.decode(text.trim()).map_err(|_| NotAKey)?);
        let bytes = <[u8; ROOT_BYTES]>::try_from(bytes.as_slice()).map_err(|_| NotAKey)?;
        Ok(Self(Zeroizing::new(bytes)))
    }

    pub(crate) fn raw(&self) -> &[u8; ROOT_BYTES] {
        &self.0
    }

    pub(crate) fn from_raw(bytes: [u8; ROOT_BYTES]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// The same text [`Self::read`] takes.
    pub fn text(&self) -> Secret {
        Secret::new(URL_SAFE_NO_PAD.encode(self.raw()))
    }

    /// The first 16 bytes of a value made from the key for this purpose, so that it tells keys
    /// apart and gives nothing of the key away.
    pub fn name(&self) -> String {
        let name: Zeroizing<[u8; 16]> = self.key(Purpose::RootKeyName);
        URL_SAFE_NO_PAD.encode(*name)
    }

    fn key<const N: usize>(&self, purpose: Purpose) -> Zeroizing<[u8; N]> {
        let mut key = Zeroizing::new([0; N]);
        // Fails only for keys longer than 8160 bytes.
        Hkdf::<Sha256>::new(Some(b"openmind"), self.0.as_slice())
            .expand(purpose.text().as_bytes(), key.as_mut_slice())
            .ok();
        key
    }

    fn cipher(&self, purpose: Purpose) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new((&*self.key(purpose)).into())
    }

    /// The same text always gives the same bytes, and only the holder of the root can make them.
    pub fn mark(&self, purpose: Purpose, text: &str) -> [u8; 32] {
        let mut mac = Hmac::<Sha256>::new((&*self.key(purpose)).into());
        mac.update(text.as_bytes());
        mac.finalize().into_bytes().into()
    }

    /// The key behind the draws of flags, for the studio's own server that decides them itself. With
    /// it one can tell what a visitor gets, and nothing else.
    pub fn draw_key(&self) -> Secret {
        // As long as in `mark`.
        let key: Zeroizing<[u8; 64]> = self.key(Purpose::FlagDraw);
        Secret::new(URL_SAFE_NO_PAD.encode(*key))
    }

    /// [`Self::mark`] as text, for a column.
    pub fn mark_text(&self, purpose: Purpose, text: &str) -> String {
        URL_SAFE_NO_PAD.encode(self.mark(purpose, text))
    }

    /// Encrypts. `about` is not hidden, but the value opens only together with it.
    pub fn seal(
        &self,
        purpose: Purpose,
        about: &str,
        plain: &Secret,
        nonce: [u8; NONCE_BYTES],
    ) -> Result<String, CannotOpen> {
        let whole = self.seal_bytes(purpose, about, plain.reveal().as_bytes(), nonce)?;
        Ok(format!("{KEY_NUMBER}.{}", URL_SAFE_NO_PAD.encode(whole)))
    }

    /// The nonce, then what is hidden.
    pub fn seal_bytes(
        &self,
        purpose: Purpose,
        about: &str,
        plain: &[u8],
        nonce: [u8; NONCE_BYTES],
    ) -> Result<Vec<u8>, CannotOpen> {
        let payload = Payload {
            msg: plain,
            aad: about.as_bytes(),
        };
        let hidden = self
            .cipher(purpose)
            .encrypt(&XNonce::from(nonce), payload)
            .map_err(|_| CannotOpen)?;
        Ok([nonce.as_slice(), &hidden].concat())
    }

    pub fn open(&self, purpose: Purpose, about: &str, sealed: &str) -> Result<Secret, CannotOpen> {
        let text = sealed
            .strip_prefix(KEY_NUMBER)
            .and_then(|rest| rest.strip_prefix('.'))
            .ok_or(CannotOpen)?;
        let whole = URL_SAFE_NO_PAD.decode(text).map_err(|_| CannotOpen)?;
        String::from_utf8(self.open_bytes(purpose, about, &whole)?)
            .map(Secret::new)
            .map_err(|_| CannotOpen)
    }

    pub fn open_bytes(
        &self,
        purpose: Purpose,
        about: &str,
        whole: &[u8],
    ) -> Result<Vec<u8>, CannotOpen> {
        let (nonce, hidden) = whole.split_first_chunk::<NONCE_BYTES>().ok_or(CannotOpen)?;
        let payload = Payload {
            msg: hidden,
            aad: about.as_bytes(),
        };
        self.cipher(purpose)
            .decrypt(&XNonce::from(*nonce), payload)
            .map_err(|_| CannotOpen)
    }
}

/// A new secret that nobody can guess, from 32 random bytes.
pub fn token(random: [u8; 32]) -> Secret {
    Secret::new(URL_SAFE_NO_PAD.encode(random))
}

/// What is stored of such a token. Enough for a text that cannot be guessed; an address or a short
/// code needs [`RootKey::mark`].
pub fn token_hash(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

/// Bytes as text that other tools show too, such as `sha256sum`.
pub fn hex(bytes: &[u8]) -> String {
    let digit = |half: u8| char::from_digit(u32::from(half), 16).unwrap_or('0');
    let digits = bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    digits.map(digit).collect()
}

/// Compares without telling by its time how much was right.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    let differences = a.iter().zip(b).fold(0, |all, (a, b)| all | (a ^ b));
    a.len() == b.len() && differences == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    #[test]
    fn a_root_key_is_exactly_32_bytes_and_is_not_printed() {
        for text in [
            "",
            "short",
            &URL_SAFE_NO_PAD.encode([1; 31]),
            &"!".repeat(43),
        ] {
            assert_eq!(RootKey::read(text).err(), Some(NotAKey));
        }
        assert_eq!(format!("{:?}", root(1)), "RootKey(..)");
    }

    #[test]
    fn a_sealed_value_opens_only_for_its_purpose_and_its_subject() {
        let plain = Secret::new("ana@example.com".to_owned());
        let sealed = root(1)
            .seal(Purpose::SignInAddress, "cha_1", &plain, [7; NONCE_BYTES])
            .unwrap();
        let open = |root: &RootKey, purpose, about, sealed: &str| root.open(purpose, about, sealed);
        assert!(!sealed.contains("ana"));
        assert_eq!(
            open(&root(1), Purpose::SignInAddress, "cha_1", &sealed),
            Ok(plain)
        );
        let changed = format!("{sealed}A");
        for (key, purpose, about, sealed) in [
            (root(2), Purpose::SignInAddress, "cha_1", sealed.as_str()),
            (root(1), Purpose::AddressHash, "cha_1", &sealed),
            (root(1), Purpose::SignInAddress, "cha_2", &sealed),
            (root(1), Purpose::SignInAddress, "cha_1", &changed),
            (root(1), Purpose::SignInAddress, "cha_1", "2.AAAA"),
            (root(1), Purpose::SignInAddress, "cha_1", "1.AAAA"),
        ] {
            assert_eq!(open(&key, purpose, about, sealed), Err(CannotOpen));
        }
    }

    #[test]
    fn a_mark_depends_on_the_root_the_purpose_and_the_text() {
        let mark = root(1).mark(Purpose::AddressHash, "a");
        assert_eq!(mark, root(1).mark(Purpose::AddressHash, "a"));
        assert_ne!(mark, root(2).mark(Purpose::AddressHash, "a"));
        assert_ne!(mark, root(1).mark(Purpose::SignInCode, "a"));
        assert_ne!(mark, root(1).mark(Purpose::AddressHash, "b"));
    }

    #[test]
    fn same_means_every_byte() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abc", b"abd"));
        assert!(!same(b"abc", b"ab"));
    }
}
