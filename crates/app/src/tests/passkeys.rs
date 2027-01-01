//! Passkeys, with a device made of code.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openmind_contract::sign_in::{
    FinishPasskey, FinishPasskeySignIn, PasskeyAsk, PasskeyProof, PasskeySignInStarted,
    PasskeyStarted, Passkeys, RecoveryCodes, RemoveAuthenticator, RemovePasskey, SecondProof,
    SecondWay, SetUp, StartPasskey, StartPasskeySignIn,
};
use openmind_core::sign_in::Client;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::EncodePublicKey;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::second_factor::{GOOD, read};
use super::sign_in::{Desk, cookie};
use super::*;
use crate::sign_in::ListPasskeys;

const CHECKED: u8 = 0x05;
const HOLDS_KEY: u8 = 0x40;

/// A phone with one passkey, that finds its owner's face each time.
pub(super) struct Device {
    key: SigningKey,
    id: Vec<u8>,
    origin: &'static str,
}

fn text(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

impl Device {
    pub(super) fn number(number: u8) -> Self {
        Self {
            key: SigningKey::from_slice(&[number; 32]).unwrap(),
            id: vec![number; 20],
            origin: "https://studio.example",
        }
    }

    fn client_data(&self, step: &str, challenge: &str) -> Vec<u8> {
        let origin = self.origin;
        let data = json!({ "type": step, "challenge": challenge, "origin": origin });
        data.to_string().into_bytes()
    }

    fn make(&self, started: &PasskeyStarted) -> FinishPasskey {
        let mut data = Sha256::digest(&started.site).to_vec();
        data.extend([CHECKED | HOLDS_KEY, 0, 0, 0, 0]);
        data.extend([0; 17]);
        data.push(u8::try_from(self.id.len()).unwrap());
        data.extend(&self.id);
        let key = p256::PublicKey::from(self.key.verifying_key());
        let key = key.to_public_key_der().unwrap();
        FinishPasskey {
            challenge_id: started.challenge_id.clone(),
            label: "Bea's phone".to_owned(),
            client_data: text(&self.client_data("webauthn.create", &started.challenge)),
            authenticator_data: text(&data),
            public_key: Some(text(key.as_bytes())),
        }
    }

    fn show(&self, asked: &PasskeyAsk) -> PasskeyProof {
        let client_data = self.client_data("webauthn.get", &asked.challenge);
        let mut data = Sha256::digest(&asked.site).to_vec();
        data.extend([CHECKED, 0, 0, 0, 0]);
        let signed = [data.as_slice(), &Sha256::digest(&client_data)].concat();
        let signature: Signature = self.key.sign(&signed);
        PasskeyProof {
            credential_id: text(&self.id),
            client_data: text(&client_data),
            authenticator_data: text(&data),
            signature: text(signature.to_der().as_bytes()),
        }
    }
}

impl Desk {
    pub(super) fn add_passkey(&self, session: &str, device: &Device) -> Outcome {
        let started = read(self.act(Some(session), &StartPasskey {}));
        self.act(Some(session), &device.make(&started))
    }

    pub(super) fn passkeys(&self, session: &str) -> Passkeys {
        read(self.read::<ListPasskeys>(Some(session)))
    }

    fn start_passkey(&self) -> PasskeySignInStarted {
        read(self.act(None, &StartPasskeySignIn {}))
    }

    fn finish_passkey(&self, started: &PasskeySignInStarted, passkey: PasskeyProof) -> Outcome {
        let finish = FinishPasskeySignIn {
            challenge_id: started.challenge_id.clone(),
            passkey,
            client: Client::Web,
        };
        self.act(None, &finish)
    }
}

#[test]
fn a_passkey_alone_makes_a_strong_sign_in_even_for_staff() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    let device = Device::number(1);
    let codes: RecoveryCodes = read(desk.add_passkey(&owner, &device));
    assert_eq!(codes.codes.len(), 10);
    assert!(desk.me(&owner).unwrap().strong);

    let started = desk.start_passkey();
    assert_eq!(started.passkey.site, "studio.example");
    assert_eq!(started.passkey.credential_ids, Vec::<String>::new());
    let shown = device.show(&started.passkey);
    let finish = FinishPasskeySignIn {
        challenge_id: started.challenge_id.clone(),
        passkey: shown.clone(),
        client: Client::Web,
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&finish).unwrap()),
        idempotency_key: Some("press-with-an-old-browser"),
    };
    let refused = desk.with(None, |ask| {
        let ask = Ask {
            connection: Connection::Older,
            ..*ask
        };
        execute::<FinishPasskeySignIn>(&desk.studio.store, &ask, sent)
    });
    assert_eq!(code(refused), Some(ProblemCode::OldConnection));
    let session = cookie(desk.finish_passkey(&started, shown.clone()));
    let me = desk.me(&session).unwrap();
    assert_eq!((me.given_name.as_str(), me.strong), ("Ana", true));
    assert!(desk.passkeys(&session).items[0].last_used_at.is_some());
    let twice = desk.finish_passkey(&started, shown);
    assert_eq!(code(twice), Some(ProblemCode::CodeOver));
}

#[test]
fn a_passkey_that_is_unknown_or_signed_for_something_else_is_refused() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    let device = Device::number(1);
    desk.add_passkey(&session, &device).unwrap();
    let started = desk.start_passkey();
    let elsewhere = Device {
        origin: "https://evil.example",
        ..Device::number(1)
    };
    let another_key = Device {
        id: device.id.clone(),
        ..Device::number(2)
    };
    let other = desk.start_passkey();
    for proof in [
        Device::number(3).show(&started.passkey),
        elsewhere.show(&started.passkey),
        another_key.show(&started.passkey),
        device.show(&other.passkey),
    ] {
        let tried = desk.finish_passkey(&started, proof);
        assert_eq!(code(tried), Some(ProblemCode::WrongCode));
    }
    let right = device.show(&started.passkey);
    assert!(desk.finish_passkey(&started, right).is_ok());
}

#[test]
fn a_passkey_ends_the_second_step_of_its_own_person_only() {
    let desk = Desk::open();
    let cleo = desk.sign_in("cleo@example.com");
    desk.add_passkey(&cleo, &Device::number(2)).unwrap();
    let bea = desk.sign_in("bea@example.com");
    desk.set_password(&bea, GOOD).unwrap();
    desk.add_passkey(&bea, &Device::number(1)).unwrap();

    let step = desk.half_way("bea@example.com");
    assert_eq!(step.ways, [SecondWay::Passkey, SecondWay::RecoveryCode]);
    let asked = step.passkey.clone().unwrap();
    assert_eq!(asked.credential_ids, [text(&[1; 20])]);
    let foreign = SecondProof::Passkey(Device::number(2).show(&asked));
    let foreign = desk.show(None, &step, foreign);
    assert_eq!(code(foreign), Some(ProblemCode::WrongCode));
    let own = SecondProof::Passkey(Device::number(1).show(&asked));
    let session = cookie(desk.show(None, &step, own));
    assert!(desk.me(&session).unwrap().strong);
}

#[test]
fn a_passkey_is_made_once_and_only_in_the_sign_in_that_asked() {
    let desk = Desk::open();
    let bea = desk.sign_in("bea@example.com");
    let cleo = desk.sign_in("cleo@example.com");
    let device = Device::number(1);
    let started: PasskeyStarted = read(desk.act(Some(&bea), &StartPasskey {}));
    assert_eq!(started.account, "bea@example.com");
    let stolen = desk.act(Some(&cleo), &device.make(&started));
    assert_eq!(code(stolen), Some(ProblemCode::CodeOver));
    assert!(desk.act(Some(&bea), &device.make(&started)).is_ok());
    // Someone who learned the id cannot take it over.
    let copied = desk.add_passkey(&cleo, &device);
    assert_eq!(code(copied), Some(ProblemCode::AlreadyThere));
    let started: PasskeyStarted = read(desk.act(Some(&bea), &StartPasskey {}));
    assert_eq!(started.credential_ids, [text(&[1; 20])]);
}

#[test]
fn the_recovery_codes_last_as_long_as_any_second_factor() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let (_, codes) = desk.add_app(&session);
    let more: RecoveryCodes = read(desk.add_passkey(&session, &Device::number(1)));
    assert_eq!((codes.len(), more.codes.len()), (10, 0));

    desk.act(Some(&session), &RemoveAuthenticator {}).unwrap();
    let ways = desk.me(&session).unwrap().second_ways;
    assert_eq!(ways, [SecondWay::Passkey, SecondWay::RecoveryCode]);
    let remove = |credential_id: String| {
        let command = RemovePasskey { credential_id };
        desk.act(Some(&session), &command)
    };
    assert_eq!(
        code(remove("no-such".to_owned())),
        Some(ProblemCode::NotFound)
    );
    assert!(remove(text(&[1; 20])).is_ok());
    assert_eq!(desk.me(&session).unwrap().second_ways, []);
    let left = "SELECT count(*) AS n FROM recovery_codes";
    assert_eq!(desk.studio.count(left), 0);
}

/// The other sign-ins are as good as this one then, so only the codes are new.
#[test]
fn another_passkey_after_the_last_code_signs_nobody_out() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.add_app(&session);
    let phone = Device::number(1);
    assert!(desk.add_passkey(&session, &phone).is_ok());
    let started = desk.start_passkey();
    let shown = phone.show(&started.passkey);
    let elsewhere = cookie(desk.finish_passkey(&started, shown));

    desk.studio.script("UPDATE recovery_codes SET used_at = 1");
    let new: RecoveryCodes = read(desk.add_passkey(&session, &Device::number(2)));
    assert_eq!(new.codes.len(), 10);
    assert!(desk.me(&elsewhere).is_ok());
}
