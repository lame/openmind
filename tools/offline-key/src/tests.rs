use std::ffi::OsString;
use std::path::{Path, PathBuf};

use openmind_core::keys::RootKey;
use openmind_core::offline::{OfflineKey, Zeroizing};
use serde_json::json;

use super::*;

struct Temp {
    path: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "openmind-offline-key-{}-{name}",
            std::process::id()
        ));
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    fn dir(&self, name: &str) -> PathBuf {
        let path = self.file(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
    }
}

fn args(parts: &[&std::ffi::OsStr]) -> Vec<OsString> {
    parts.iter().map(|part| (*part).to_os_string()).collect()
}

fn run_both(parts: &[&std::ffi::OsStr]) -> Result<(String, String), Failed> {
    let mut out = Vec::new();
    let mut err = Vec::new();
    dispatch(&args(parts), &mut out, &mut err).map(|()| {
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    })
}

fn run(parts: &[&std::ffi::OsStr]) -> Result<String, Failed> {
    run_both(parts).map(|(out, _)| out)
}

fn offline(seed: u8) -> OfflineKey {
    OfflineKey::from_seed(Zeroizing::new([seed; 64]))
}

fn root(letter: &str) -> RootKey {
    RootKey::read(&letter.repeat(43)).unwrap()
}

fn write_key_text(path: &Path, name: &str, key_text: &str) {
    let text = format!(
        "Openmind offline key, the private half. Whoever has it can open every company's backups.\n  name : {name}  \n  key :  {key_text}  \n"
    );
    std::fs::write(path, text).unwrap();
}

fn write_key(path: &Path, key: &OfflineKey, name: &str) {
    write_key_text(path, name, key.text().reveal());
}

fn sealed(key: &OfflineKey, company: &str, root: &RootKey, chance: u8) -> String {
    key.sealing_key()
        .seal(company, root, Zeroizing::new([chance; 32]))
        .unwrap()
}

fn write_copies(path: &Path, copies: &serde_json::Value) {
    std::fs::write(path, serde_json::to_string(copies).unwrap()).unwrap();
}

fn harbour_copies(key: &OfflineKey, old_root: &RootKey, new_root: &RootKey) -> serde_json::Value {
    json!([
        {
            "instance_id": "ins_1",
            "company": "harbour-yoga",
            "root_key": old_root.name(),
            "offline_key": key.sealing_key().name(),
            "sealed": sealed(key, "harbour-yoga", old_root, 1),
            "made_at": "2026-12-30T09:00:00Z",
            "seen_at": "2026-12-30T10:00:00Z",
        },
        {
            "instance_id": "ins_1",
            "company": "harbour-yoga",
            "root_key": new_root.name(),
            "offline_key": key.sealing_key().name(),
            "sealed": sealed(key, "harbour-yoga", new_root, 2),
            "made_at": "2026-12-30T09:30:00Z",
            "seen_at": "2026-12-30T11:00:00.500Z",
        }
    ])
}

#[test]
fn make_writes_a_private_file_and_prints_only_the_public_half() {
    let temp = Temp::new("make");
    let file = temp.file("offline.key");
    let printed = run(&["make".as_ref(), file.as_os_str()]).unwrap();
    let content = std::fs::read_to_string(&file).unwrap();
    assert!(content.starts_with(
        "Openmind offline key, the private half. Whoever has it can open every company's backups.\n"
    ));
    let key = keyfile::load(&file).unwrap();
    let sealing = key.sealing_key();
    assert!(content.contains(&format!("\nname: {}\n", sealing.name())));
    assert!(content.contains(&format!("\nkey: {}\n", key.text().reveal())));
    assert!(printed.contains(&format!("name: {}", sealing.name())));
    assert!(printed.contains(&format!("OFFLINE_KEY: {}", sealing.line())));
    assert!(!printed.contains(key.text().reveal()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn make_refuses_an_existing_file_and_a_missing_folder() {
    let temp = Temp::new("existing");
    let existing = temp.file("existing.key");
    std::fs::write(&existing, "kept").unwrap();
    assert!(matches!(
        run(&["make".as_ref(), existing.as_os_str()]),
        Err(Failed::Existing)
    ));
    assert_eq!(std::fs::read_to_string(&existing).unwrap(), "kept");
    let missing = temp.file("missing").join("offline.key");
    assert!(matches!(
        run(&["make".as_ref(), missing.as_os_str()]),
        Err(Failed::NoFolder)
    ));
}

#[test]
fn make_refuses_a_place_inside_git_also_through_a_link() {
    let temp = Temp::new("git");
    let repo = temp.dir("repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let inside = repo.join("offline.key");
    assert!(matches!(
        run(&["make".as_ref(), inside.as_os_str()]),
        Err(Failed::InGit)
    ));
    assert!(!inside.exists());
    #[cfg(unix)]
    linked_into_git(&temp, &repo);
}

#[cfg(unix)]
fn linked_into_git(temp: &Temp, repo: &Path) {
    use std::os::unix::fs::symlink;
    let link = temp.file("linked");
    symlink(repo, &link).unwrap();
    let through_link = link.join("nested");
    std::fs::create_dir_all(&through_link).unwrap();
    let file = through_link.join("offline.key");
    assert!(matches!(
        run(&["make".as_ref(), file.as_os_str()]),
        Err(Failed::InGit)
    ));
    assert!(!file.exists());
}

#[test]
fn check_without_copies_proves_the_key_and_accepts_spaces() {
    let temp = Temp::new("check-only");
    let file = temp.file("offline.key");
    let key = offline(7);
    write_key(&file, &key, &key.sealing_key().name());
    let printed = run(&["check".as_ref(), file.as_os_str()]).unwrap();
    let sealing = key.sealing_key();
    assert_eq!(
        printed,
        format!(
            "{} works\nOFFLINE_KEY: {}\n",
            sealing.name(),
            sealing.line()
        )
    );
    assert!(!printed.contains(key.text().reveal()));
}

#[test]
fn check_refuses_a_name_that_is_a_slip_in_typing() {
    let temp = Temp::new("slip");
    let file = temp.file("offline.key");
    let key = offline(7);
    write_key(&file, &key, "not-the-name-of-this-key");
    let failed = run(&["check".as_ref(), file.as_os_str()]).unwrap_err();
    assert!(matches!(failed, Failed::NameMismatch));
    let text = failed.to_string();
    assert!(text.contains("slip in typing"), "{text}");
    assert!(text.contains("paper"), "{text}");
    assert!(!text.contains(key.text().reveal()));
}

#[test]
fn check_refuses_a_slip_in_the_key_line() {
    let temp = Temp::new("key-slip");
    let file = temp.file("offline.key");
    let key = offline(7);
    let original = key.text();
    let text = original.reveal();
    let middle = text.len() / 2 - 1;
    for at in [0, middle] {
        let mut chars: Vec<char> = text.chars().collect();
        chars[at] = if chars[at] == 'A' { 'B' } else { 'A' };
        let changed: String = chars.into_iter().collect();
        write_key_text(&file, &key.sealing_key().name(), &changed);
        let failed = run(&["check".as_ref(), file.as_os_str()]).unwrap_err();
        assert!(matches!(failed, Failed::NameMismatch), "{at}");
    }
}

#[test]
fn check_with_copies_marks_the_copy_in_use() {
    let temp = Temp::new("check-copies");
    let key_file = temp.file("offline.key");
    let copies_file = temp.file("copies.json");
    let key = offline(7);
    let old_root = root("A");
    let new_root = root("E");
    write_key(&key_file, &key, &key.sealing_key().name());
    let copies = harbour_copies(&key, &old_root, &new_root);
    write_copies(&copies_file, &copies);
    let printed = run(&[
        "check".as_ref(),
        key_file.as_os_str(),
        copies_file.as_os_str(),
    ])
    .unwrap();
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("harbour-yoga"));
    assert!(lines[0].contains(&old_root.name()));
    assert!(lines[0].contains("opens"));
    assert!(!lines[0].contains("(in use)"));
    assert!(lines[1].contains(&new_root.name()));
    assert!(lines[1].contains("opens"));
    assert!(lines[1].contains("(in use)"));
    assert!(!printed.contains(old_root.text().reveal()));
}

fn wrong_copies(key: &OfflineKey, other: &OfflineKey) -> serde_json::Value {
    let old_root = root("A");
    let new_root = root("E");
    json!([
        {
            "company": "harbour-yoga",
            "root_key": old_root.name(),
            "offline_key": key.sealing_key().name(),
            "sealed": sealed(key, "harbour-yoga", &old_root, 3),
            "seen_at": "2026-12-30T11:00:00Z",
        },
        {
            "company": "lagoon-yoga",
            "root_key": other.sealing_key().name(),
            "offline_key": other.sealing_key().name(),
            "sealed": sealed(other, "lagoon-yoga", &old_root, 4),
            "seen_at": "2026-12-30T11:00:00Z",
        },
        {
            "company": "wrong-yoga",
            "root_key": new_root.name(),
            "offline_key": key.sealing_key().name(),
            "sealed": sealed(key, "wrong-yoga", &old_root, 5),
            "seen_at": "2026-12-30T11:00:00Z",
        }
    ])
}

#[test]
fn check_does_not_pass_over_an_empty_list() {
    let temp = Temp::new("check-empty");
    let key_file = temp.file("offline.key");
    let copies_file = temp.file("copies.json");
    let key = offline(7);
    write_key(&key_file, &key, &key.sealing_key().name());
    write_copies(&copies_file, &json!([]));
    let parts = [
        "check".as_ref(),
        key_file.as_os_str(),
        copies_file.as_os_str(),
    ];
    assert!(matches!(run(&parts), Err(Failed::NoCopies)));
}

#[test]
fn check_with_copies_fails_when_no_copy_in_use_opens() {
    let temp = Temp::new("check-fails");
    let key_file = temp.file("offline.key");
    let copies_file = temp.file("copies.json");
    let key = offline(7);
    let other = offline(8);
    write_key(&key_file, &key, &key.sealing_key().name());
    let wrong = wrong_copies(&key, &other);
    write_copies(&copies_file, &wrong);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let failed = dispatch(
        &args(&[
            "check".as_ref(),
            key_file.as_os_str(),
            copies_file.as_os_str(),
        ]),
        &mut out,
        &mut err,
    )
    .unwrap_err();
    assert!(matches!(failed, Failed::NoCopyInUse(_)));
    let printed = String::from_utf8(out).unwrap();
    assert!(printed.contains(&format!(
        "needs the offline key {}",
        other.sealing_key().name()
    )));
    assert!(printed.contains("does not open"));
    let new_root = root("E");
    assert!(!printed.contains(&format!("{} opens", new_root.name())));
}

#[test]
fn open_prints_the_copy_in_use_or_the_named_one() {
    let temp = Temp::new("open");
    let key_file = temp.file("offline.key");
    let copies_file = temp.file("copies.json");
    let key = offline(7);
    let old_root = root("A");
    let new_root = root("E");
    write_key(&key_file, &key, &key.sealing_key().name());
    let copies = harbour_copies(&key, &old_root, &new_root);
    write_copies(&copies_file, &copies);
    let (printed, err) = run_both(&[
        "open".as_ref(),
        key_file.as_os_str(),
        copies_file.as_os_str(),
        "harbour-yoga".as_ref(),
    ])
    .unwrap();
    assert_eq!(printed, format!("{}\n", new_root.text().reveal()));
    assert!(!printed.contains(key.text().reveal()));
    assert!(!printed.contains(old_root.text().reveal()));
    assert!(err.contains(&old_root.name()));
    assert!(err.contains("other copies"));
    assert!(err.contains("backup does not open"));
    let (named, named_err) = run_both(&[
        "open".as_ref(),
        key_file.as_os_str(),
        copies_file.as_os_str(),
        "harbour-yoga".as_ref(),
        old_root.name().as_ref(),
    ])
    .unwrap();
    assert_eq!(named, format!("{}\n", old_root.text().reveal()));
    assert!(named_err.contains(&new_root.name()));
}

#[test]
fn open_lists_the_names_when_no_copy_was_ever_seen() {
    let temp = Temp::new("open-unseen");
    let key_file = temp.file("offline.key");
    let copies_file = temp.file("copies.json");
    let key = offline(7);
    let old_root = root("A");
    let new_root = root("E");
    write_key(&key_file, &key, &key.sealing_key().name());
    let unseen = json!([
        {
            "company": "harbour-yoga",
            "root_key": old_root.name(),
            "offline_key": key.sealing_key().name(),
            "sealed": sealed(&key, "harbour-yoga", &old_root, 1),
            "seen_at": null,
        },
        {
            "company": "harbour-yoga",
            "root_key": new_root.name(),
            "offline_key": key.sealing_key().name(),
            "sealed": sealed(&key, "harbour-yoga", &new_root, 2),
            "seen_at": null,
        }
    ]);
    write_copies(&copies_file, &unseen);
    let failed = run(&[
        "open".as_ref(),
        key_file.as_os_str(),
        copies_file.as_os_str(),
        "harbour-yoga".as_ref(),
    ])
    .unwrap_err();
    let text = failed.to_string();
    assert!(text.contains("give the root key name"), "{text}");
    assert!(text.contains(&old_root.name()), "{text}");
    assert!(text.contains(&new_root.name()), "{text}");
}

#[test]
fn open_refuses_another_key_and_an_unknown_company() {
    let temp = Temp::new("open-refusal");
    let key_file = temp.file("offline.key");
    let copies_file = temp.file("copies.json");
    let key = offline(7);
    let other = offline(8);
    let the_root = root("A");
    write_key(&key_file, &key, &key.sealing_key().name());
    let copies = json!([
        {
            "company": "harbour-yoga",
            "root_key": the_root.name(),
            "offline_key": other.sealing_key().name(),
            "sealed": sealed(&other, "harbour-yoga", &the_root, 1),
            "seen_at": "2026-12-30T10:00:00Z",
        }
    ]);
    write_copies(&copies_file, &copies);
    let failed = run(&[
        "open".as_ref(),
        key_file.as_os_str(),
        copies_file.as_os_str(),
        "harbour-yoga".as_ref(),
    ])
    .unwrap_err();
    assert!(matches!(failed, Failed::NeedsOther(_)));
    let missing = run(&[
        "open".as_ref(),
        key_file.as_os_str(),
        copies_file.as_os_str(),
        "lagoon-yoga".as_ref(),
    ])
    .unwrap_err();
    assert!(matches!(missing, Failed::NoSuchCompany(_)));
}

#[test]
fn wrong_arguments_print_the_three_usages() {
    for parts in [vec![], vec!["make".as_ref()], vec!["nothing".as_ref()]] {
        let failed = run(&parts).unwrap_err();
        assert!(matches!(failed, Failed::Usage));
        let text = failed.to_string();
        assert!(text.contains("offline-key make <file>"), "{text}");
        assert!(
            text.contains("offline-key check <file> [<copies>]"),
            "{text}"
        );
        assert!(
            text.contains("offline-key open <file> <copies> <company> [<root key name>]"),
            "{text}"
        );
    }
}
