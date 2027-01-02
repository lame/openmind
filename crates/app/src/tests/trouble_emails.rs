//! What the owners are told by email when their installation needs a person.

use jiff::SignedDuration;
use openmind_core::sign_in::after;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::FaultKind;
use openmind_testkit::messages::Mailbox;

use super::office::Office;
use super::telling::{give_bo_an_address, post};
use super::*;

/// Ana and Bo own a studio where all is well, and only the watch has something to do.
struct Watched {
    office: Office,
    mail: Mailbox,
    now: Timestamp,
}

const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;

fn well() -> Watched {
    let mut office = Office::open();
    give_bo_an_address(&office);
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email',
           'ana@example.com', 1);
         UPDATE people SET locale = 'es' WHERE given_name = 'Bo';
         INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         VALUES ('rol_00000000020000000000000000', 'per_00000000020000000000000000', 'owner', 0);
         INSERT INTO backups (backup_id, schema_version, state, started_at)
         VALUES ('bak_00000000010000000000000000', 1, 'checked', unixepoch('2027-01-05T08:00:00Z') * 1000);",
    );
    let from = Secret::new("studio@example.com".to_owned());
    let secrets = &mut office.studio.secrets;
    secrets.variables = Values::from_iter([(Variable::EmailFrom, from)]);
    let watched = Watched {
        now: office.now,
        office,
        mail: Mailbox::default(),
    };
    watched.others_rest();
    watched
}

impl Watched {
    fn others_rest(&self) {
        let changed = self.office.studio.store.change(&mut |repos| {
            for job in JobName::ALL
                .into_iter()
                .filter(|job| *job != JobName::WatchHealth)
            {
                let next = after(self.now, SignedDuration::from_hours(24 * 365));
                repos.jobs().went_well(job, self.now, next)?;
            }
            Ok(Ending::Keep)
        });
        changed.unwrap();
    }

    /// Lets this time go by, a quarter of an hour at a time.
    fn wait(&mut self, minutes: i64) {
        for _ in 0..minutes / 15 {
            self.now = after(self.now, SignedDuration::from_mins(15));
            post(&self.office, self.now, &self.mail);
        }
    }

    /// Who was written to since, and how each subject begins.
    fn told(&self) -> Vec<(String, String)> {
        let sent = self.mail.sent.take().into_iter();
        let mut told: Vec<_> = sent
            .map(|one| (one.to.as_str().to_owned(), one.subject))
            .collect();
        told.sort();
        told
    }

    fn keeps_backups_fresh(&self) {
        self.script("UPDATE backups SET started_at = unixepoch('2028-01-01T08:00:00Z') * 1000");
    }

    fn script(&self, sql: &'static str) {
        self.office.studio.script(sql);
    }
}

fn both(english: &str, spanish: &str) -> Vec<(String, String)> {
    let line = |to: &str, subject: &str| (to.to_owned(), format!("Harbour Yoga: {subject}"));
    vec![
        line("ana@example.com", english),
        line("bo@example.com", spanish),
    ]
}

const MAKE_A_BACKUP: &str = "INSERT INTO backups (backup_id, schema_version, state, started_at)
     VALUES ('bak_00000000020000000000000000', 1, 'checked', unixepoch('2027-01-10T08:00:00Z') * 1000)";

#[test]
fn an_old_backup_leads_to_one_email_for_each_owner_and_one_when_it_is_over() {
    let mut watched = well();
    watched.wait(DAY);
    assert_eq!(watched.told(), []);

    // The backup is 36 hours old at eight in the evening of the 6th.
    watched.wait(DAY);
    let sent = watched.mail.sent.borrow().clone();
    let ana = sent
        .iter()
        .find(|one| one.to.as_str() == "ana@example.com")
        .unwrap();
    assert!(ana.text.contains("Settings, Backups"), "{}", ana.text);
    assert!(
        ana.text.contains("Wednesday, January 6 at 3:"),
        "{}",
        ana.text
    );
    assert!(!ana.text.contains("database"), "{}", ana.text);
    let needed = both("Openmind needs you", "Openmind te necesita");
    assert_eq!(watched.told(), needed);

    watched.wait(3 * DAY);
    assert_eq!(watched.told(), []);

    watched.script(MAKE_A_BACKUP);
    watched.wait(HOUR);
    assert_eq!(watched.told(), []);
    watched.wait(HOUR);
    assert_eq!(
        watched.told(),
        both("all is well again", "todo vuelve a estar bien")
    );
    watched.wait(6 * HOUR);
    assert_eq!(watched.told(), []);
}

#[test]
fn nobody_is_told_where_a_monitoring_does_it_or_nothing_is_real_or_sent() {
    let ways: [fn(&mut Secrets); 3] = [
        |secrets| secrets.is_monitored = true,
        |secrets| secrets.is_test = true,
        |secrets| secrets.variables = Values::default(),
    ];
    for way in ways {
        let mut watched = well();
        way(&mut watched.office.studio.secrets);
        watched.wait(3 * DAY);
        assert_eq!(watched.told(), []);
    }
    let mut watched = well();
    watched.wait(3 * DAY);
    assert_eq!(watched.told().len(), 2);
}

#[test]
fn an_owner_who_is_kept_out_hears_nothing() {
    let mut watched = well();
    watched.script("UPDATE people SET state = 'archived' WHERE given_name = 'Bo'");
    watched.wait(3 * DAY);
    let told = watched.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, "ana@example.com");
}

#[test]
fn an_email_that_was_lost_comes_again_after_a_day() {
    let mut watched = well();
    watched.wait(DAY);
    *watched.mail.faults.borrow_mut() = vec![FaultKind::Refused; 2];
    watched.wait(DAY);
    assert_eq!(watched.told(), []);
    assert!(watched.mail.faults.borrow().is_empty());
    watched.wait(DAY);
    let needed = both("Openmind needs you", "Openmind te necesita");
    assert_eq!(watched.told(), needed);
    watched.wait(3 * DAY);
    assert_eq!(watched.told(), []);
}

#[test]
fn what_was_given_up_is_never_called_well() {
    let mut watched = well();
    watched.keeps_backups_fresh();
    watched.script(
        "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         VALUES ('eff_00000000990000000000000000', 'SendReceipt', '{}', 'background', 'one', 'safe',
           'lane', 'needs_person', unixepoch('2027-01-05T14:00:00Z') * 1000, 0, 0)",
    );
    watched.wait(DAY);
    assert_eq!(watched.told().len(), 2);
    watched.wait(3 * DAY);
    let told = both("nothing more went wrong", "no falló nada más");
    assert_eq!(watched.told(), told);
}

const NOTICE: &str =
    "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
       run_after, give_up_at, created_at)
     VALUES ('eff_00000000990000000000000000', 'SendNotice',
       '{\"kind\":\"SendNotice\",\"about\":{\"person\":\"per_00000000010000000000000000\",\"notice\":\"passkey_added\"}}',
       'background', 'one', 'safe', 'lane', 'waiting', unixepoch('2027-01-05T14:00:00Z') * 1000,
       unixepoch('2027-01-07T14:00:00Z') * 1000, 0)";

/// Someone adds a passkey first, and sets up emails later.
#[test]
fn what_found_no_sender_goes_out_once_there_is_one_and_raises_no_alarm() {
    let mut watched = well();
    watched.keeps_backups_fresh();
    let from = std::mem::take(&mut watched.office.studio.secrets.variables);
    watched.script(NOTICE);
    *watched.mail.faults.borrow_mut() = vec![FaultKind::SignIn];
    watched.wait(3 * HOUR);
    assert_eq!(watched.told(), []);
    let waits = "SELECT count(*) AS n FROM effects WHERE state = 'needs_person'";
    assert_eq!(watched.office.studio.count(waits), 1);

    watched.office.studio.secrets.variables = from;
    watched.wait(DAY);
    let told = watched.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].1.contains("passkey"), "{told:?}");
    assert_eq!(watched.office.studio.count(waits), 0);
}

/// Another email shows that the sender works. What is too late to help needs nobody then.
#[test]
fn a_code_that_found_no_sender_raises_no_alarm_once_another_email_went_out() {
    let mut watched = well();
    watched.keeps_backups_fresh();
    watched.script(
        "INSERT INTO effects (effect_id, kind, effect_json, fault_json, class, once_key, repeat,
           lane, state, run_after, give_up_at, created_at)
         VALUES ('eff_00000000980000000000000000', 'SendSignInCode', '{}', '{\"fault\":\"no\"}',
           'background', 'code', 'safe', 'code', 'needs_person',
           unixepoch('2027-01-05T14:00:00Z') * 1000, unixepoch('2027-01-05T14:10:00Z') * 1000, 0)",
    );
    watched.script(NOTICE);
    watched.wait(3 * DAY);
    assert_eq!(watched.told().len(), 1);
    let gone = "SELECT count(*) AS n FROM effects WHERE state = 'dropped'";
    assert_eq!(watched.office.studio.count(gone), 1);
}

/// The email about it cannot go out either, and would come with all the others.
#[test]
fn a_sender_that_was_broken_for_hours_and_is_mended_raises_no_alarm() {
    let mut watched = well();
    watched.keeps_backups_fresh();
    watched.script(NOTICE);
    *watched.mail.faults.borrow_mut() = vec![FaultKind::SignIn; 30];
    watched.wait(4 * HOUR);
    assert_eq!(watched.told(), []);
    let planned = "SELECT count(*) AS n FROM effects WHERE kind = 'TellOfTrouble'";
    assert_eq!(watched.office.studio.count(planned), 2);

    watched.mail.faults.borrow_mut().clear();
    watched.wait(3 * DAY);
    let told = watched.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].1.contains("passkey"), "{told:?}");
}

#[test]
fn codes_that_found_no_sender_are_asked_for_again_and_raise_no_alarm() {
    let mut watched = well();
    watched.keeps_backups_fresh();
    watched.script(
        "INSERT INTO effects (effect_id, kind, effect_json, fault_json, class, once_key, repeat,
           lane, state, run_after, give_up_at, created_at)
         SELECT 'eff_0000000098000000000000000' || value, 'SendSignInCode', '{}',
           '{\"fault\":\"no\"}', 'background', 'code' || value, 'safe', 'code' || value,
           'needs_person', unixepoch('2027-01-05T14:00:00Z') * 1000,
           unixepoch('2027-01-05T14:10:00Z') * 1000, 0
         FROM json_each('[1,2,3,4,5,6]')",
    );
    watched.wait(3 * DAY);
    assert_eq!(watched.told(), []);
}

/// It may have gone out after the backup was made.
#[test]
fn what_found_no_sender_waits_for_a_word_after_a_restore() {
    let mut watched = well();
    watched.keeps_backups_fresh();
    watched.script(NOTICE);
    watched.script("UPDATE effects SET state = 'needs_person'");
    let studio = &watched.office.studio;
    let copy = studio.copy(watched.now);
    studio.script("UPDATE effects SET state = 'dropped'; DELETE FROM effects");
    studio.put_back(&copy, watched.now);
    watched.wait(DAY);
    let about = watched.told();
    assert!(
        about.iter().all(|one| !one.1.contains("passkey")),
        "{about:?}"
    );
    assert_ne!(about, []);
    let held = "SELECT count(*) AS n FROM effects WHERE state = 'needs_person'
        AND kind = 'SendNotice'";
    assert_eq!(watched.office.studio.count(held), 1);
}

#[test]
fn what_failed_is_named_with_the_page_to_open() {
    let mut watched = well();
    watched.keeps_backups_fresh();
    watched.script(
        "INSERT INTO own_address (one, origin) VALUES (1, 'https://studio.example')
           ON CONFLICT (one) DO UPDATE SET origin = excluded.origin;
         INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         VALUES ('eff_00000000990000000000000000', 'RemoveCard', '{}', 'background', 'one', 'safe',
           'lane', 'needs_person', unixepoch('2027-01-05T15:30:00Z') * 1000, 0, 0)",
    );
    watched.wait(4 * HOUR);
    let sent = watched.mail.sent.borrow().clone();
    let of = |to: &str| sent.iter().find(|one| one.to.as_str() == to).unwrap();
    let (ana, bo) = (&of("ana@example.com").text, &of("bo@example.com").text);
    let named = "Not sent: 1 payment, refund or saved card, last tried on Tuesday, January 5 at 10:30 AM.\n\
         Settings, Payments: https://studio.example/settings/payments\n";
    assert!(ana.contains(named), "{ana}");
    assert!(
        ana.contains("System health: https://studio.example/settings/health"),
        "{ana}"
    );
    assert!(!ana.contains("Connected apps"), "{ana}");
    assert!(bo.contains("Sin enviar: 1 pago, reembolso"), "{bo}");
}

/// Everything else waits for a person then. This is what calls one.
#[test]
fn after_a_restore_it_goes_out_while_other_messages_wait() {
    let mut watched = well();
    watched.wait(3 * DAY);
    assert_eq!(watched.told().len(), 2);
    watched.script(
        "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         SELECT 'eff_00000000990000000000000000', 'TellOfTrouble', effect_json, 'background',
           'another', 'safe', lane, 'waiting', run_after, run_after + 999999999999, created_at
         FROM effects WHERE kind = 'TellOfTrouble' LIMIT 1",
    );
    let studio = &watched.office.studio;
    let copy = studio.copy(watched.now);
    studio.put_back(&copy, watched.now);
    watched.keeps_backups_fresh();
    watched.wait(3 * DAY);
    let sent = watched.mail.sent.borrow().clone();
    assert!(
        sent[0].text.contains("npx openmind-host held"),
        "{}",
        sent[0].text
    );
    assert!(!sent[0].text.contains("last night"), "{}", sent[0].text);
    assert_eq!(
        watched.told(),
        both("Openmind needs you", "Openmind te necesita")
    );
    let held = "SELECT count(*) AS n FROM effects WHERE state = 'needs_person'";
    assert_eq!(watched.office.studio.count(held), 1);

    // The one from before the restore is about another time.
    let store = &watched.office.studio.store;
    openmind_ports::backups::Replacer::let_go(
        store,
        openmind_ports::backups::HeldGoes::Out,
        watched.now,
    )
    .unwrap();
    watched.others_rest();
    watched.wait(3 * HOUR);
    assert_eq!(
        watched.told(),
        both("all is well again", "todo vuelve a estar bien")
    );
    let left = "SELECT count(*) AS n FROM effects WHERE state NOT IN ('done', 'dropped')";
    assert_eq!(watched.office.studio.count(left), 0);
}
