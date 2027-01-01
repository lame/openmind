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
    INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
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
    INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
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

/// Staff wrote it down since. It would open the account that keeps a card.
#[test]
fn an_address_that_came_later_opens_no_account_with_a_card_after_a_restore() {
    let with_card =
        "INSERT INTO payment_customers (person_id, merchant_id, provider_customer, read_at)
         VALUES ('per_00000000040000000000000000', 'mer_00000000010000000000000000', 'cus_1', 1);
         INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind,
           brand, last4, is_default, state)
         VALUES ('card', 'per_00000000040000000000000000', 'mer_00000000010000000000000000', 'pm_1',
           'card', 'visa', '4242', 1, 'usable');";
    let later =
        "UPDATE people SET state = 'active' WHERE person_id = 'per_00000000040000000000000000';
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary,
           added_later) VALUES ('cnt_00000000040000000000000000', 'per_00000000040000000000000000',
           'email', 'later@example.com', 0, 1, 1);
         UPDATE guardianships SET with_role = 1;";
    let after = |before: &'static str, since: &'static str| {
        let mut past = Past::new();
        past.office.studio.script(THEN);
        past.office.studio.script(before);
        let old = past.back_up();
        past.go_to("2027-01-08T14:00:00Z");
        past.office.studio.script(since);
        past.office.studio.script(later);
        assert_eq!(past.refusal(&old, false), None);
        past
    };
    let usable = "SELECT count(*) AS n FROM payment_methods WHERE state = 'usable'";
    let kept = after(with_card, "");
    assert_eq!(
        (comes_in(&kept, "later@example.com"), kept.count(usable)),
        (None, 1)
    );
    let with_role = "SELECT count(*) AS n FROM guardianships WHERE with_role = 1";
    assert_eq!(kept.count(with_role), 1);
    // Without a card there is nothing to keep closed.
    let bare = after("", "");
    assert_eq!(comes_in(&bare, "later@example.com"), Some(id(4)));
    // A manager let them in, and the cards were forgotten. They stay so.
    let forgotten = after(
        with_card,
        "UPDATE payment_methods SET state = 'removed', is_default = 0;
         DELETE FROM payment_customers;",
    );
    let known = "SELECT count(*) AS n FROM payment_customers";
    assert_eq!((forgotten.count(usable), forgotten.count(known)), (0, 0));
    assert_eq!(comes_in(&forgotten, "later@example.com"), Some(id(4)));
    // Another card was saved since, which the copy does not have.
    let renewed = after(
        with_card,
        "UPDATE payment_methods SET state = 'removed', is_default = 0;
         UPDATE payment_customers SET read_at = 2;
         INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind,
           brand, last4, is_default, state)
         VALUES ('new', 'per_00000000040000000000000000', 'mer_00000000010000000000000000', 'pm_2',
           'card', 'visa', '4343', 1, 'usable');",
    );
    assert_eq!(
        (
            comes_in(&renewed, "later@example.com"),
            renewed.count(usable)
        ),
        (None, 0)
    );
}

const CARDS: &str = "
    INSERT INTO payment_customers (person_id, merchant_id, provider_customer, read_at)
    VALUES ('per_00000000020000000000000000', 'mer_00000000010000000000000000', 'cus_1', 1);
    INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind,
      brand, last4, is_default, state)
    VALUES ('old', 'per_00000000020000000000000000', 'mer_00000000010000000000000000', 'pm_1',
        'card', 'visa', '4242', 1, 'usable'),
      ('next', 'per_00000000020000000000000000', 'mer_00000000010000000000000000', 'pm_2',
        'card', 'visa', '4343', 0, 'usable');";

#[test]
fn memberships_are_paid_with_the_card_of_today() {
    let after = |since: &'static str| {
        let mut past = Past::new();
        past.office.studio.script(CARDS);
        let old = past.back_up();
        past.go_to("2027-01-08T14:00:00Z");
        past.office.studio.script(since);
        assert_eq!(past.refusal(&old, false), None);
        past
    };
    let in_use = "SELECT count(*) AS n FROM payment_methods
         WHERE payment_method_id = 'next' AND is_default = 1 AND state = 'usable'";
    let usable = "SELECT count(*) AS n FROM payment_methods WHERE state = 'usable'";
    let unread = "SELECT count(*) AS n FROM payment_customers WHERE read_at IS NULL";
    let removed = after(
        "UPDATE payment_methods SET state = 'removed', is_default = 0 WHERE payment_method_id = 'old';
         UPDATE payment_methods SET is_default = 1 WHERE payment_method_id = 'next';
         UPDATE payment_customers SET read_at = 2;",
    );
    // Nothing was saved since, so all of their cards are known.
    let counts = [in_use, usable, unread].map(|sql| removed.count(sql));
    assert_eq!(counts, [1, 1, 0]);
    let chosen = after(
        "UPDATE payment_methods SET is_default = 0 WHERE payment_method_id = 'old';
         UPDATE payment_methods SET is_default = 1 WHERE payment_method_id = 'next';",
    );
    assert_eq!([in_use, usable].map(|sql| chosen.count(sql)), [1, 2]);
}

/// A first card that was saved since is not in the copy, and Stripe has it.
#[test]
fn whom_stripe_knows_since_is_known_and_waits_to_be_read() {
    let past = then_and_since(CARDS);
    let unread = "SELECT count(*) AS n FROM payment_customers
         WHERE provider_customer = 'cus_1' AND read_at IS NULL";
    assert_eq!(past.count(unread), 1);
}

#[test]
fn a_guardian_whose_record_went_into_a_newer_one_still_looks_after_them() {
    let past = then_and_since(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'New', 'One', 'active', 0, 0);
         UPDATE guardianships SET guardian_id = 'per_00000000090000000000000000';
         UPDATE people SET state = 'merged', merged_into = 'per_00000000090000000000000000'
         WHERE person_id = 'per_00000000010000000000000000';",
    );
    let guardians = "SELECT count(*) AS n FROM guardianships
         WHERE guardian_id = 'per_00000000010000000000000000'
           AND dependent_id = 'per_00000000030000000000000000'";
    assert_eq!(past.count(guardians), 1);
}

#[test]
fn a_guardian_through_a_role_is_one_only_with_a_role() {
    let kept = then_and_since("UPDATE guardianships SET with_role = 1;");
    let links = "SELECT count(*) AS n FROM guardianships WHERE with_role = 1";
    assert_eq!(kept.count(links), 1);
    let gone = then_and_since(
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay, with_role)
         VALUES ('per_00000000020000000000000000', 'per_00000000030000000000000000', 1, 1, 1);",
    );
    let none = "SELECT count(*) AS n FROM guardianships
         WHERE guardian_id = 'per_00000000020000000000000000'";
    assert_eq!(gone.count(none), 0);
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
