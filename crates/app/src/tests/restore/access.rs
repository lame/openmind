//! Whoever lost their way in since the copy was made does not get it back with the copy.

use super::*;

/// Ana's old address, a second one of Bo's, Ana as guardian of Cy, and two websites.
const THEN: &str = "
    INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
    VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email',
        'old@example.com', 1, 1),
      ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email',
        'shared@example.com', 1, 1),
      ('cnt_00000000030000000000000000', 'per_00000000020000000000000000', 'phone',
        '+12025550103', 0, 1);
    INSERT INTO guardianships VALUES
      ('per_00000000010000000000000000', 'per_00000000030000000000000000', 1, 1);
    INSERT INTO sites (site_id, name, origins_json, returns_json, allows_json, created_at, version)
    VALUES ('gone', 'Gone', '[\"https://gone.example.com\"]', '[]', '[]', 0, 1),
      ('kept', 'Kept', '[\"https://a.example.com\",\"https://b.example.com\"]', '[]', '[]', 0, 1);";

const SINCE: &str = "
    UPDATE contact_points SET value = 'new@example.com'
    WHERE contact_point_id = 'cnt_00000000010000000000000000';
    UPDATE contact_points SET person_id = 'per_00000000030000000000000000'
    WHERE contact_point_id = 'cnt_00000000020000000000000000';
    DELETE FROM guardianships;
    INSERT INTO guardianships VALUES
      ('per_00000000020000000000000000', 'per_00000000030000000000000000', 1, 0);
    UPDATE people SET state = 'archived' WHERE person_id = 'per_00000000020000000000000000';
    UPDATE people SET state = 'active' WHERE person_id = 'per_00000000040000000000000000';
    UPDATE sites SET removed_at = 9, origins_json = '[]' WHERE site_id = 'gone';
    UPDATE sites SET origins_json = '[\"https://a.example.com\"]' WHERE site_id = 'kept';";

fn then_and_since(since: &'static str) -> Past {
    let mut past = Past::new();
    past.office.studio.script(THEN);
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(since);
    assert_eq!(past.refusal(&old, false), None);
    past
}

fn comes_in(past: &Past, address: &str) -> Option<Id<openmind_core::id::Person>> {
    let mut found = None;
    let read = past.office.studio.store.look(&mut |repos| {
        found = repos.people().who_signs_in(&address.parse().unwrap())?;
        Ok(())
    });
    assert_eq!(read, Ok(()));
    found
}

#[test]
fn an_address_opens_the_account_that_it_opens_today() {
    let past = then_and_since(SINCE);
    assert_eq!(comes_in(&past, "old@example.com"), None);
    assert_eq!(comes_in(&past, "new@example.com"), Some(id(1)));
    assert_eq!(comes_in(&past, "shared@example.com"), Some(id(3)));
    let phone = "SELECT count(*) AS n FROM contact_points WHERE kind = 'phone'";
    assert_eq!(past.count(phone), 1);
    // The desk finds people by the address of today, and not by the one that is gone.
    let words = "SELECT count(*) AS n FROM person_words WHERE word LIKE 'new@%'";
    let old = "SELECT count(*) AS n FROM person_words WHERE word LIKE 'old@%'";
    assert_eq!((past.count(words), past.count(old)), (1, 0));
}

#[test]
fn guardians_archived_people_and_websites_are_as_today() {
    let past = then_and_since(SINCE);
    let guardians = "SELECT count(*) AS n FROM guardianships
         WHERE guardian_id = 'per_00000000020000000000000000' AND can_pay = 0";
    let all = "SELECT count(*) AS n FROM guardianships";
    assert_eq!((past.count(guardians), past.count(all)), (1, 1));
    let archived = "SELECT count(*) AS n FROM people WHERE state = 'archived'
         AND person_id = 'per_00000000020000000000000000'";
    let gone = "SELECT count(*) AS n FROM people WHERE state = 'archived'";
    assert_eq!((past.count(archived), past.count(gone)), (1, 1));
    let sites = "SELECT count(*) AS n FROM sites WHERE removed_at IS NULL";
    let origins = "SELECT count(*) AS n FROM sites, json_each(origins_json)";
    assert_eq!((past.count(sites), past.count(origins)), (1, 1));
}

/// Both records went into one that is newer than the copy, so the copy has only the two.
#[test]
fn an_address_of_a_record_that_came_later_stays_with_the_same_human() {
    let past = then_and_since(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'New', 'One', 'active', 0, 0);
         UPDATE contact_points SET person_id = 'per_00000000090000000000000000'
         WHERE contact_point_id = 'cnt_00000000020000000000000000';
         UPDATE people SET state = 'merged', merged_into = 'per_00000000090000000000000000'
         WHERE person_id = 'per_00000000020000000000000000';",
    );
    assert_eq!(comes_in(&past, "shared@example.com"), Some(id(2)));
}

#[test]
fn a_record_that_went_into_an_archived_one_is_archived() {
    let past = then_and_since(
        "UPDATE people SET state = 'merged', merged_into = 'per_00000000030000000000000000'
         WHERE person_id = 'per_00000000020000000000000000';
         UPDATE people SET state = 'archived'
         WHERE person_id = 'per_00000000030000000000000000';",
    );
    let archived = "SELECT count(*) AS n FROM people WHERE state = 'archived' AND person_id IN
         ('per_00000000020000000000000000', 'per_00000000030000000000000000')";
    assert_eq!(past.count(archived), 2);
}

#[test]
fn a_role_can_do_what_it_can_do_today() {
    let mut past = Past::new();
    past.office.studio.script(
        "INSERT INTO custom_roles (custom_role_id, name, permissions_json, version, created_at)
         VALUES ('rol_1', 'Desk', '[\"people_view\",\"people_edit\"]', 1, 0),
           ('rol_2', 'Old', '[\"people_view\"]', 1, 0);",
    );
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "UPDATE custom_roles SET permissions_json = '[\"people_view\"]' WHERE custom_role_id = 'rol_1';
         UPDATE custom_roles SET archived_at = 9 WHERE custom_role_id = 'rol_2';",
    );
    assert_eq!(past.refusal(&old, false), None);
    let rights = "SELECT count(*) AS n FROM custom_roles, json_each(permissions_json)";
    let gone = "SELECT count(*) AS n FROM custom_roles WHERE archived_at = 9";
    assert_eq!((past.count(rights), past.count(gone)), (2, 1));
}

/// Restoring the wrong one forgets what is newer than it. Only the one from just before knows that.
#[test]
fn after_a_wrong_backup_the_newest_one_comes_first() {
    let mut past = Past::new();
    let wrong = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    let right = past.back_up();
    past.go_to("2027-01-09T14:00:00Z");
    let newest = past.back_up();
    let comes = |past: &Past, id| past.refusal(id, true).is_none();
    assert!(comes(&past, &wrong));
    past.go_to("2027-01-09T14:10:00Z");
    let after = past.back_up();
    let first = Some(RestoreRefusal::NewestFirst);
    assert_eq!(past.refusal(&right, true), first);
    // The wrong one once more: now each of two backups knows what no other does.
    let tried = [&wrong, &newest, &after, &right, &newest, &right];
    let came = tried.map(|id| comes(&past, id));
    assert_eq!(came, [true, false, true, false, true, true]);
}

#[test]
fn the_order_holds_when_the_newest_one_is_gone_but_for_whoever_may_lose_today() {
    let mut past = Past::new();
    let wrong = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    let right = past.back_up();
    past.go_to("2027-01-09T14:00:00Z");
    past.back_up();
    assert_eq!(past.refusal(&wrong, true), None);
    let newest = "DELETE FROM backups WHERE backup_id = (SELECT max(backup_id) FROM backups);";
    past.office.studio.script(newest);
    past.back_up();
    assert_eq!(
        past.refusal(&right, true),
        Some(RestoreRefusal::NewestFirst)
    );
    assert_eq!(past.refusal(&right, false), None);
}
