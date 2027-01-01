//! What the server says about many made-up texts and numbers, for each kind of field. The web app
//! says it again while someone types, and its test compares the two.

use openmind_contract::typed::{Line, Lines, Within, misfits};
use openmind_core::looks::{Form, forms};
use openmind_core::password::{WeakPassword, check_strength};
use openmind_core::secret::Secret;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Each of them is tried on every kind, because what is right for one is often wrong for another.
const TEXTS: &[&str] = &[
    "",
    " ",
    "\u{a0}",
    "a",
    " a ",
    "\u{feff}a",
    "Ana",
    "Ana Díaz",
    "a\u{301}bcdef",
    "Harbour",
    "👋🏽",
    "a\nb",
    "a \n b\n",
    "a\r\nb",
    "\tab\ncd",
    "a\tb",
    "a\u{0}b",
    "a\u{85}b",
    "a\u{2028}b",
    "ana@example.com",
    " ana@example.com ",
    "ANA+news@mail.example.com",
    "aña@niño.example",
    "ana@example",
    "ana@@example.com",
    "ana@example..com",
    "ana@.example.com",
    "@example.com",
    "ana example.com",
    "ana@exam ple.com",
    "Ana <ana@example.com>",
    "ana@example.com,bo@example.com",
    "+1 305 555 0123",
    "+13055550123",
    "+1 (305) 555-0123",
    "+44.20.7946.0000",
    "305 555 0123",
    "0013055550123",
    "+0 305 555 0123",
    "+1305",
    "+1234567890123456",
    "+1 305 555 0123 ext 4",
    "+１３０５５５５０１２３",
    "harbour-yoga",
    "harbour--yoga",
    "-harbour",
    "harbour-",
    "Harbour-Yoga",
    "harbour_yoga",
    "yoga2",
    "en",
    "es-US",
    "es-us",
    "EN",
    "eng",
    "english",
    "America/New_York",
    "Europe/Madrid",
    "UTC",
    "Etc/GMT+5",
    "America/Nowhere",
    "New York",
    "USD",
    "usd",
    "US",
    "us",
    "U1",
    "USDT",
    "SPRING-27",
    "spring",
    "2027",
    "S-1",
    "AB",
    "SPRING 27",
    "ABCDEFGHIJKLMNOPQRSTU",
    "https://example.com",
    "https://example.com/",
    "https://example.com:8443/a?b=c#d",
    "https://example.com/a b",
    "https://niño.example/clases",
    "https://example",
    "https://ana@example.com",
    "https://example.com\\a",
    "https:///a",
    "https://?a.b",
    "HTTPS://example.com",
    "http://example.com",
    "ftp://example.com",
    "javascript:alert(1)",
    "example.com",
    "#yoga",
    "yoga_27",
    "#yoga at home",
    "#",
    "##yoga",
    "niños",
    "#336699",
    "#33aaFF",
    "336699",
    "#36f",
    "#33669g",
    "2027-01-08",
    " 2027-01-08 ",
    "2027-1-8",
    "2027-02-30",
    "2027-13-01",
    "2028-02-29",
    "20270108",
    "1/8/2027",
    "0000-01-01",
    "09:30",
    "09:30:15",
    "9:30",
    "24:00",
    "23:60",
    "09:30:60",
    "9:30 AM",
    "0930",
    "2027-01-08T09:30:00Z",
    "2027-01-08T09:30:00.5Z",
    "2027-01-08T09:30:00-05:00",
    "2027-01-08T09:30Z",
    "2027-01-08T09:30:00",
    "2027-01-08 09:30:00Z",
    "AC00000000000000000000000000000000",
    "AC000000000000000000000000000000aF",
    "ac00000000000000000000000000000000",
    "AC0000000000000000",
    "ABCD-EFGH-2345-6789",
    "abcd efgh 1034 wxyz",
    "ABCD-EFGH-2345-678",
    "ÀBCD-EFGH-2345-678",
    "1234 5678",
    "1234-5678",
    "1234\u{2003}5678",
    "1234567",
    "123456789",
    "１２３４５６７８",
    "123456",
    " 123 456 ",
    "123-456",
    "12345",
    "１２３４５６",
    "abcd.efgh/2345+wxyz",
    "aaaaaaaaaaa",
    "ab-ab-ab-ab",
    "abcabcabcd",
    "  three te ",
    "three blue teapots",
    "İİİİİİİİİİabc",
    "SK00000000000000000000000000000000",
    "MG00000000000000000000000000000000",
    "MG0000000000000000000000000000000g",
];

const NUMBERS: &[i64] = &[
    -1,
    0,
    1,
    2,
    19,
    20,
    21,
    255,
    256,
    65_535,
    65_536,
    4_294_967_295,
    5_000_000_000,
];

pub fn cases() -> Value {
    json!({
        "texts": TEXTS,
        "kinds": forms().iter().map(kind).collect::<Vec<_>>(),
        "words": [
            words::<Line<1, 6>>("line", 1, 6),
            words::<Line<0, 6>>("line", 0, 6),
            words::<Line<3, 40>>("line", 3, 40),
            words::<Lines<1, 6>>("lines", 1, 6),
            words::<Lines<0, 200>>("lines", 0, 200),
        ],
        "passwords": TEXTS.iter().map(|text| password(text)).collect::<Vec<_>>(),
        "numbers": NUMBERS,
        "wholes": [
            wholes::<Within<u8, 0, 255>>(0, 255),
            wholes::<Within<u16, 1, 20>>(1, 20),
            wholes::<Within<u32, 1, { u32::MAX }>>(1, u32::MAX),
        ],
    })
}

/// What is wrong with it as a new password.
fn password(text: &str) -> Value {
    let wrong = check_strength(&Secret::new(text.to_owned())).err();
    json!(wrong.map(|weak| match weak {
        WeakPassword::TooShort => "too_short",
        WeakPassword::TooLong => "too_long",
        WeakPassword::WellKnown => "well_known",
    }))
}

/// Which of the texts it can be read from.
fn kind(form: &Form) -> Value {
    let reads: Vec<_> = TEXTS
        .iter()
        .map(|text| u8::from((form.reads)(text)))
        .collect();
    json!({
        "kind": form.looks.kind,
        "pattern": form.looks.pattern,
        "most": form.looks.longest,
        "is_whole": form.looks.is_whole,
        "reads": reads,
    })
}

fn words<T: DeserializeOwned + Serialize>(is: &str, least: u32, most: u32) -> Value {
    let says: Vec<_> = TEXTS.iter().map(|text| says::<T>(json!(text))).collect();
    json!({ "is": is, "least": least, "most": most, "says": says })
}

fn wholes<T: DeserializeOwned + Serialize>(least: u32, most: u32) -> Value {
    let says: Vec<_> = NUMBERS.iter().map(|one| says::<T>(json!(one))).collect();
    json!({ "least": least, "most": most, "says": says })
}

/// The first thing that is wrong with it as a field of this type, as a request is checked.
fn says<T: DeserializeOwned + Serialize>(sent: Value) -> Value {
    let read: Result<T, _> = serde_json::from_value(sent);
    let field = read.map(|field| misfits(|| serde_json::to_string(&field).ok()));
    match field {
        Ok(wrong) => json!(wrong.first().map(|one| one.code)),
        Err(_) => json!("unreadable"),
    }
}
