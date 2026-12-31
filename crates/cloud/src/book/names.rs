//! Names an operator may give an instance: they become a Worker, a bucket and an address. Names of
//! our own buckets and addresses stay ours.

const SHORTEST: usize = 3;
const LONGEST: usize = 40;
const RESERVED: &[&str] = &[
    "www", "api", "admin", "app", "mail", "status", "control", "static", "assets", "help",
    "support", "billing",
];

pub fn is_good_name(name: &str) -> bool {
    let is_length = (SHORTEST..=LONGEST).contains(&name.len());
    let is_chars = name
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    let starts_well = name
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase());
    let ends_well = name.bytes().next_back().is_some_and(|byte| byte != b'-');
    let is_single = !name.contains("--");
    let is_free = !RESERVED.contains(&name) && !name.starts_with("openmind");
    is_length && is_chars && starts_well && ends_well && is_single && is_free
}
