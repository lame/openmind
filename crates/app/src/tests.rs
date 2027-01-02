use jiff::Timestamp;
use openmind_contract::company::ChangeCompany;
use openmind_contract::instance::Instance;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Actor, ApiScope, HeldRole, Role, RoleAt, Scope, Strength};
use openmind_core::connection::Connection;
use openmind_core::id::{Id, Kind};
use openmind_core::keys::RootKey;
use openmind_core::secret::Secret;
use openmind_core::variable::{Values, Variable};
use openmind_ports::ambient::IdSource;
use openmind_ports::database::{Database, DbFault, Sql};
use openmind_store::repos::SqlStore;
use openmind_testkit::ambient::{CountedBytes, CountedIds, EXAMPLE_ROOT};
use openmind_testkit::google::{APP_ID, APP_SECRET};
use openmind_testkit::sqlite::Sqlite;
use openmind_testkit::websites::SomeWebsites;
use schemars::JsonSchema;

use crate::action::{Ask, Command, Query, Secrets};
use crate::actions::{self, Action, Failed, Input, Outcome, Sent, Visit};
use crate::company::GetInstance;
use crate::run::{answer, execute, preview};
use crate::sign_in::EXAMPLE_SET_UP_CODE;

mod about;
mod accounts;
mod agents;
mod apart;
mod arrivals;
mod backups;
mod bills;
mod board;
mod board_week;
mod book_checks;
mod booking;
mod books;
mod budget;
mod campaigns;
mod cards;
mod cash;
mod change_sets;
mod changing;
mod class_bills;
mod clips;
mod courses;
mod credit;
mod deposits;
mod desk;
mod desk_computers;
mod discounts;
mod due;
mod erasing;
mod expenses;
mod experiments;
mod exports;
mod favorites;
mod feeds;
mod first_steps;
mod flag_plans;
mod flag_tests;
mod flags;
mod forms;
mod gift_cards;
mod history;
mod holding;
mod homes;
mod imports;
mod joining;
mod ledger;
mod ledger_care;
mod ledger_files;
mod levels;
mod linked;
mod links;
mod live;
mod marketing;
mod media;
mod moving;
mod moving_across;
mod notes;
mod office;
mod older_browsers;
mod on_site;
mod online;
mod openid;
mod outside;
mod own_check_in;
mod passes;
mod passkeys;
mod pay;
mod people;
mod permissions;
mod photos;
mod places;
mod private;
mod products;
mod rebuild;
mod recorded;
mod reports;
mod requests;
mod restore;
mod roles;
mod rules;
mod sales;
mod scans;
mod schedule;
mod second_factor;
mod series;
mod services;
mod sign_in;
mod sites;
mod snapshot;
mod sold;
mod standing;
mod started;
mod substitutes;
mod tax_rates;
mod telling;
mod texts;
mod time_cards;
mod trouble_emails;
mod try_out;
mod upkeep;
mod variables;
mod videos;
mod watch;
mod webhooks;

const KEY: &str = "a-key-of-one-press";
const NOTHING: Sent<'static> = Sent {
    input: Input::Json("{}"),
    idempotency_key: None,
};

fn id<K: Kind>(number: u8) -> Id<K> {
    Id::example(number)
}

fn secrets() -> Secrets {
    Secrets {
        root: RootKey::read(EXAMPLE_ROOT).unwrap(),
        set_up_code: Some(Secret::new(EXAMPLE_SET_UP_CODE.to_owned())),
        variables: [
            (Variable::GoogleAppId, APP_ID),
            (Variable::GoogleAppSecret, APP_SECRET),
            (
                Variable::MailchimpAppId,
                openmind_testkit::mailchimp::APP_ID,
            ),
            (
                Variable::MailchimpAppSecret,
                openmind_testkit::mailchimp::APP_SECRET,
            ),
        ]
        .map(|(name, value)| (name, Secret::new(value.to_owned())))
        .into_iter()
        .collect(),
        given: Values::default(),
        is_test: false,
        is_monitored: false,
    }
}

/// The JSON of an answer.
fn body(outcome: Outcome) -> Result<String, Failed> {
    outcome.map(|answer| answer.body)
}

fn owns_all() -> Vec<RoleAt> {
    vec![RoleAt {
        role: HeldRole::Named(Role::Owner),
        at: Scope::Company,
    }]
}

fn owner(number: u8) -> Actor {
    Actor::Person {
        id: id(number),
        roles: owns_all(),
        held_back: Vec::new(),
        strength: Strength::Strong,
    }
}

struct Studio {
    store: SqlStore<Sqlite>,
    ids: CountedIds,
    bytes: CountedBytes,
    secrets: Secrets,
    /// Its books are wrong on purpose.
    is_spoiled: std::cell::Cell<bool>,
    /// The copy for reports, once someone asked for one.
    beside: apart::Beside,
}

impl Studio {
    /// As a debit: what is owed or earned is below zero.
    fn holds(&self, account: &str) -> i64 {
        let mut sums = Vec::new();
        let read: Result<_, DbFault> = self.store.0.transact(|tx| {
            sums = tx.rows(
                "SELECT coalesce(sum(amount_cents), 0) AS n FROM journal_lines WHERE account = ?",
                &[account.into()],
                |row| row.int("n"),
            )?;
            Ok(())
        });
        assert_eq!(read, Ok(()));
        sums[0]
    }

    fn empty() -> Self {
        Self {
            store: SqlStore(recorded::new_database()),
            ids: CountedIds::default(),
            bytes: CountedBytes::default(),
            secrets: secrets(),
            is_spoiled: std::cell::Cell::default(),
            beside: apart::Beside::default(),
        }
    }

    fn set_up() -> Self {
        let studio = Self::empty();
        studio.script(
            "INSERT INTO company VALUES (1, 'com_1', 'Harbour Yoga', 'en', '{}', '{}', 1, 0);
             INSERT INTO merchants VALUES
               ('mer_00000000010000000000000000', 'Harbour', 'USD', 'America/New_York', 'none', 'setup', NULL, 0);
             INSERT INTO studios VALUES
               ('stu_00000000110000000000000000', 'both', 'mer_00000000010000000000000000', 'a', 'A', 'America/New_York', 'es-US', '{}', 'open', 0, 1),
               ('stu_00000000120000000000000000', 'both', 'mer_00000000010000000000000000', 'b', 'B', 'America/New_York', 'en', '{}', 'open', 0, 1),
               ('stu_00000000130000000000000000', 'both', 'mer_00000000010000000000000000', 'c', 'C', 'America/New_York', 'fr', '{}', 'closed', 0, 1);
             INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('per_00000000010000000000000000', 'Ana', 'Diaz', 'active', 0, 0);",
        );
        // The first numbers name what stands here already.
        for _ in 0..20 {
            studio.ids.next("per");
        }
        studio
    }

    fn script(&self, sql: &'static str) {
        self.store.0.transact(|tx| tx.script(sql)).unwrap();
    }

    fn count(&self, sql: &'static str) -> i64 {
        let rows: Result<Vec<i64>, DbFault> = self
            .store
            .0
            .look(|tx| tx.rows(sql, &[], |row| row.int("n")));
        rows.unwrap()[0]
    }

    fn ask<'a>(&'a self, actor: &'a Actor) -> Ask<'a> {
        Ask {
            actor,
            page: None,
            connection: Connection::Unknown,
            network: "",
            at_box: None,
            now: Timestamp::UNIX_EPOCH,
            origin: "https://studio.example",
            ids: &self.ids,
            session: None,
            desk: None,
            entropy: &self.bytes,
            secrets: &self.secrets,
            sends_marketing: true,
            outside: None,
            pieces: None,
        }
    }

    fn send(&self, actor: &Actor, command: &ChangeCompany, key: Option<&str>) -> Outcome {
        let input = serde_json::to_string(command).unwrap();
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: key,
        };
        execute::<ChangeCompany>(&self.store, &self.ask(actor), sent)
    }

    fn instance(&self) -> Result<Instance, Failed> {
        let text = answer::<GetInstance>(&self.store, &self.ask(&Actor::Visitor), NOTHING)?;
        Ok(serde_json::from_str(&text.body).unwrap())
    }
}

fn named(name: &str, version: u32) -> ChangeCompany {
    ChangeCompany {
        name: name.to_owned().into(),
        version,
        ..ChangeCompany::example()
    }
}

fn code<T>(outcome: Result<T, Failed>) -> Option<ProblemCode> {
    outcome.err().map(|failed| failed.problem.code)
}

#[test]
fn an_instance_says_who_it_is() {
    let instance = Studio::set_up().instance().unwrap();
    assert_eq!(instance.name, "Harbour Yoga");
    // A closed studio's language is no longer one of the company's.
    assert_eq!(instance.languages, ["en", "es-US"]);
}

#[test]
fn before_the_set_up_there_is_nothing_to_show() {
    let studio = Studio::empty();
    assert_eq!(code(studio.instance()), Some(ProblemCode::NotSetUp));
    let change = studio.send(&owner(1), &named("A", 1), Some(KEY));
    assert_eq!(code(change), Some(ProblemCode::NotSetUp));
}

#[test]
fn a_change_is_kept_with_its_event() {
    let studio = Studio::set_up();
    let done = studio.send(&owner(1), &named(" Bay Yoga ", 1), Some(KEY));
    assert_eq!(body(done).as_deref(), Ok(r#"{"version":2}"#));
    assert_eq!(studio.instance().unwrap().name, "Bay Yoga");
    let events = "SELECT count(*) AS n FROM events
                  WHERE kind = 'CompanyChanged' AND actor_kind = 'person'";
    assert_eq!(studio.count(events), 1);
}

#[test]
fn the_same_request_sent_twice_happens_once() {
    let studio = Studio::set_up();
    let first = studio.send(&owner(1), &named("Bay Yoga", 1), Some(KEY));
    let second = studio.send(&owner(1), &named("Bay Yoga", 1), Some(KEY));
    assert!(first.is_ok());
    assert_eq!(first, second);
    assert_eq!(studio.count("SELECT count(*) AS n FROM events"), 1);
}

#[test]
fn a_key_belongs_to_one_request_of_one_person() {
    let studio = Studio::set_up();
    let first = studio.send(&owner(1), &named("Bay Yoga", 1), Some(KEY));
    assert!(first.is_ok());
    let another = studio.send(&owner(1), &named("Bay Pilates", 2), Some(KEY));
    assert_eq!(code(another), Some(ProblemCode::KeyUsedBefore));
    let someone_else = studio.send(&owner(2), &named("Bay Pilates", 2), Some(KEY));
    assert!(someone_else.is_ok());
}

#[test]
fn a_change_without_a_good_key_is_refused() {
    let studio = Studio::set_up();
    let long = "k".repeat(129);
    for key in [None, Some(""), Some("short"), Some(long.as_str())] {
        let sent = studio.send(&owner(1), &named("Bay Yoga", 1), key);
        assert_eq!(
            code(sent),
            Some(ProblemCode::NeedsIdempotencyKey),
            "{key:?}"
        );
    }
}

#[test]
fn a_change_to_what_someone_else_changed_is_refused_and_leaves_no_trace() {
    let studio = Studio::set_up();
    let first = studio.send(&owner(1), &named("Bay Yoga", 1), Some(KEY));
    assert!(first.is_ok());
    let late = studio.send(&owner(2), &named("Sea Yoga", 1), Some(KEY));
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(studio.instance().unwrap().name, "Bay Yoga");
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM command_receipts"),
        1
    );
}

#[test]
fn a_refused_request_can_be_sent_again_with_its_key() {
    let studio = Studio::set_up();
    let refused = studio.send(&owner(1), &named("", 1), Some(KEY));
    assert_eq!(code(refused), Some(ProblemCode::WrongFields));
    let mended = studio.send(&owner(1), &named("Bay Yoga", 1), Some(KEY));
    assert!(mended.is_ok());
}

#[test]
fn a_form_hears_about_every_wrong_field_at_once() {
    let mut wrong = named("  ", 1);
    wrong.default_language = "English".into();
    wrong.brand.color = Some("red".into());
    let studio = Studio::set_up();
    let failed = studio.send(&owner(1), &wrong, Some(KEY)).unwrap_err();
    let fields = failed.problem.fields.iter();
    let fields: Vec<_> = fields
        .map(|wrong| (wrong.field.as_str(), wrong.code))
        .collect();
    assert_eq!(failed.problem.status, 422);
    assert_eq!(
        fields,
        [
            ("name", FieldCode::Missing),
            ("default_language", FieldCode::WrongForm),
            ("brand.color", FieldCode::WrongForm),
        ]
    );
}

#[test]
fn a_preview_answers_and_changes_nothing() {
    let studio = Studio::set_up();
    let input = serde_json::to_string(&named("Bay Yoga", 1)).unwrap();
    let would = preview::<ChangeCompany>(&studio.store, &studio.ask(&owner(1)), &input);
    assert_eq!(body(would).as_deref(), Ok(r#"{"version":2}"#));
    assert_eq!(studio.instance().unwrap().name, "Harbour Yoga");
    assert_eq!(studio.count("SELECT count(*) AS n FROM events"), 0);
    let refused = preview::<ChangeCompany>(&studio.store, &studio.ask(&Actor::Visitor), &input);
    assert_eq!(code(refused), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn an_agent_needs_the_grant_and_never_does_what_only_a_person_may() {
    let studio = Studio::set_up();
    let agent = |scopes: &[ApiScope]| Actor::Agent {
        person: id(1),
        roles: owns_all(),
        held_back: Vec::new(),
        grant: id(1),
        scopes: scopes.to_vec(),
    };
    let look = |actor: &Actor| {
        code(answer::<GetInstance>(
            &studio.store,
            &studio.ask(actor),
            NOTHING,
        ))
    };
    assert_eq!(look(&agent(&[ApiScope::ReadPublic])), None);
    assert_eq!(look(&agent(&[])), Some(ProblemCode::NotAllowed));
    let agent = agent(&[ApiScope::EditSite]);
    let change = studio.send(&agent, &named("Bay Yoga", 1), Some(KEY));
    assert_eq!(code(change), Some(ProblemCode::NeedsPerson));
}

#[test]
fn a_problem_never_repeats_what_was_sent() {
    let studio = Studio::set_up();
    let sent = Sent {
        input: Input::Json(r#"{"note":"something private"}"#),
        idempotency_key: None,
    };
    let failed =
        answer::<GetInstance>(&studio.store, &studio.ask(&Actor::Visitor), sent).unwrap_err();
    assert_eq!(failed.problem.code, ProblemCode::UnreadableRequest);
    assert!(!format!("{failed:?}").contains("private"));
}

#[test]
fn a_broken_database_is_a_problem_with_a_cause_for_the_log() {
    let studio = Studio::set_up();
    studio.script("UPDATE company SET brand_json = 'not json'");
    let failed = studio.instance().unwrap_err();
    assert_eq!(failed.problem.code, ProblemCode::Unavailable);
    let column = "brand_json";
    assert_eq!(failed.cause, Some(DbFault::Corrupt { column }));
}

/// Examples that name something only a real sign-in makes, or that come too late.
const REFUSED: &[(&str, ProblemCode)] = &[
    // The example names a studio that is not there.
    ("get_sales_days", ProblemCode::NotFound),
    // The example has no address yet.
    ("let_client_in", ProblemCode::NotFound),
    // Only an email has a link that opens something.
    ("sign_up_for_webinar", ProblemCode::NotFound),
    ("say_host_is_here", ProblemCode::NotFound),
    ("leave_webinar", ProblemCode::NotFound),
    ("claim_live_gift", ProblemCode::NotFound),
    ("invite_to_meeting", ProblemCode::NotFound),
    ("report_live_trouble", ProblemCode::NotFound),
    ("plan_live", ProblemCode::NotFound),
    ("change_live", ProblemCode::NotFound),
    ("stop_live", ProblemCode::NotFound),
    ("get_live_guests", ProblemCode::NotFound),
    // What the service with the videos says comes from outside.
    ("watch_video", ProblemCode::ServiceUnavailable),
    ("start_video", ProblemCode::ServiceUnavailable),
    ("check_videos", ProblemCode::ServiceUnavailable),
    ("bring_in_videos", ProblemCode::ServiceUnavailable),
    ("change_video", ProblemCode::NotFound),
    ("remove_video", ProblemCode::NotFound),
    ("stop_marketing", ProblemCode::NotFound),
    ("pause_we_miss_you", ProblemCode::NotFound),
    ("look_at_letter", ProblemCode::NotFound),
    ("answer_letter", ProblemCode::NotFound),
    ("take_letter_offer", ProblemCode::NotFound),
    ("set_letter_language", ProblemCode::NotFound),
    ("count_auto_email", ProblemCode::NotFound),
    ("change_auto_email", ProblemCode::NotFound),
    ("turn_auto_email", ProblemCode::NotFound),
    ("test_auto_email", ProblemCode::NotFound),
    ("count_audience", ProblemCode::NotFound),
    ("create_campaign", ProblemCode::NotFound),
    ("change_campaign", ProblemCode::NotFound),
    ("schedule_campaign", ProblemCode::NotFound),
    ("cancel_campaign", ProblemCode::NotFound),
    ("test_campaign", ProblemCode::NotFound),
    ("change_metric", ProblemCode::NotFound),
    ("get_flag_test_results", ProblemCode::NotFound),
    ("create_flag_test", ProblemCode::WrongFields),
    ("change_flag_test", ProblemCode::NotFound),
    ("start_flag_test", ProblemCode::NotFound),
    ("stop_flag_test", ProblemCode::NotFound),
    ("list_flag_test_visitors", ProblemCode::NotFound),
    ("get_flag_use", ProblemCode::NotFound),
    ("set_up", ProblemCode::AlreadySetUp),
    ("finish_email_sign_in", ProblemCode::CodeOver),
    ("finish_my_email", ProblemCode::CodeOver),
    ("make_my_main_email", ProblemCode::NotFound),
    ("remove_my_email", ProblemCode::NotFound),
    ("remove_my_service", ProblemCode::NotFound),
    ("sign_out_person", ProblemCode::NotFound),
    ("block_sign_in", ProblemCode::NotFound),
    ("allow_sign_in", ProblemCode::NotFound),
    ("reset_second_factor", ProblemCode::NotFound),
    ("get_openid_asked", ProblemCode::OriginNotListed),
    ("allow_openid", ProblemCode::OriginNotListed),
    // The clock here stands at 1970, and those days are still to come.
    ("attendance_report", ProblemCode::WrongFields),
    ("retention_report", ProblemCode::WrongFields),
    ("report_people", ProblemCode::WrongFields),
    ("sales_report", ProblemCode::WrongFields),
    ("report_orders", ProblemCode::WrongFields),
    // Nobody asks from a page of a website here.
    ("start_site_sign_in", ProblemCode::OriginNotListed),
    ("finish_site_sign_in", ProblemCode::OriginNotListed),
    ("renew_site_session", ProblemCode::OriginNotListed),
    ("end_site_session", ProblemCode::OriginNotListed),
    ("get_site_sign_in_asked", ProblemCode::OriginNotListed),
    ("allow_site_sign_in", ProblemCode::OriginNotListed),
    ("end_my_site_session", ProblemCode::NotFound),
    ("read_export", ProblemCode::NotFound),
    ("read_all_tables", ProblemCode::NotFound),
    ("sign_in_with_password", ProblemCode::WrongPassword),
    ("finish_passkey_sign_in", ProblemCode::CodeOver),
    ("finish_passkey", ProblemCode::CodeOver),
    ("remove_passkey", ProblemCode::NotFound),
    ("start_outside_sign_in", ProblemCode::NotFound),
    ("finish_outside_sign_in", ProblemCode::CodeOver),
    ("remove_sign_in_provider", ProblemCode::NotFound),
    ("start_confirm", ProblemCode::NotFound),
    ("remove_variable", ProblemCode::NotFound),
    ("forget_deployment", ProblemCode::NotFound),
    // No key for tests was made.
    ("read_test_variables", ProblemCode::NotAllowed),
    // Only a website's server gets them.
    ("get_flag_rules", ProblemCode::NotAllowed),
    ("finish_second_step", ProblemCode::CodeOver),
    // Each needs a browser that is a computer of the desk.
    ("unlock_desk", ProblemCode::NotFound),
    ("register_desk_computer", ProblemCode::NotFound),
    ("change_desk_computer", ProblemCode::NotFound),
    ("open_desk_computer", ProblemCode::NotFound),
    ("end_desk_computer", ProblemCode::NotFound),
    ("confirm_authenticator", ProblemCode::NotFound),
    ("renew_recovery_codes", ProblemCode::NotFound),
    ("remove_authenticator", ProblemCode::NotFound),
    ("end_session", ProblemCode::NotFound),
    ("change_role", ProblemCode::NotFound),
    ("archive_role", ProblemCode::NotFound),
    ("take_role", ProblemCode::NotFound),
    ("rename_client_level", ProblemCode::NotFound),
    ("archive_client_level", ProblemCode::NotFound),
    ("give_client_level", ProblemCode::NotFound),
    ("end_client_level", ProblemCode::NotFound),
    ("change_studio", ProblemCode::NotFound),
    ("open_studio", ProblemCode::NotFound),
    ("close_studio", ProblemCode::NotFound),
    ("create_location", ProblemCode::NotFound),
    ("change_location", ProblemCode::NotFound),
    ("archive_location", ProblemCode::NotFound),
    ("create_room", ProblemCode::NotFound),
    ("change_room", ProblemCode::NotFound),
    ("archive_room", ProblemCode::NotFound),
    ("list_at_desk", ProblemCode::NotFound),
    ("add_expense", ProblemCode::NotLive),
    ("remove_expense", ProblemCode::NotFound),
    ("list_pay", ProblemCode::NotFound),
    ("get_pay_statement", ProblemCode::NotFound),
    ("list_pay_terms", ProblemCode::NotFound),
    ("agree_pay", ProblemCode::NotFound),
    ("end_pay_terms", ProblemCode::NotFound),
    ("add_pay_extra", ProblemCode::NotFound),
    ("remove_pay_extra", ProblemCode::NotFound),
    ("hold_pay", ProblemCode::NotFound),
    ("release_pay", ProblemCode::NotFound),
    ("mark_pay_paid", ProblemCode::NotFound),
    ("change_product", ProblemCode::NotFound),
    ("archive_product", ProblemCode::NotFound),
    ("set_price", ProblemCode::NotFound),
    ("end_price", ProblemCode::NotFound),
    ("change_discount", ProblemCode::NotFound),
    ("end_tax_rate", ProblemCode::NotFound),
    ("get_board", ProblemCode::NotFound),
    ("get_week_plan", ProblemCode::NotFound),
    ("get_time_card", ProblemCode::NotFound),
    ("list_time_cards", ProblemCode::NotFound),
    ("get_pay_hours", ProblemCode::NotFound),
    ("save_time_line", ProblemCode::NotFound),
    ("remove_time_line", ProblemCode::NotFound),
    ("send_week", ProblemCode::NotFound),
    ("approve_week", ProblemCode::WrongMoment),
    ("give_back_week", ProblemCode::WrongMoment),
    ("set_hour_limits", ProblemCode::NotFound),
    ("set_pay_period", ProblemCode::NotFound),
    ("get_task", ProblemCode::NotFound),
    ("list_closed_tasks", ProblemCode::NotFound),
    ("create_task", ProblemCode::NotFound),
    ("change_task", ProblemCode::NotFound),
    ("move_task", ProblemCode::NotFound),
    ("postpone_task", ProblemCode::NotFound),
    ("comment_on_task", ProblemCode::NotFound),
    ("create_project", ProblemCode::NotFound),
    ("change_project", ProblemCode::NotFound),
    ("change_service", ProblemCode::NotFound),
    ("archive_service", ProblemCode::NotFound),
    ("change_form", ProblemCode::NotFound),
    ("publish_form", ProblemCode::NotFound),
    ("set_form_services", ProblemCode::NotFound),
    ("archive_form", ProblemCode::NotFound),
    // Its month is not over yet in 1970.
    ("close_month", ProblemCode::WrongFields),
    ("get_cash_drawer", ProblemCode::NotFound),
    ("count_cash", ProblemCode::NotFound),
    // Nobody asked Stripe about the keys.
    ("connect_card_account", ProblemCode::ServiceUnavailable),
    ("connect_texts", ProblemCode::ServiceUnavailable),
    ("check_texts", ProblemCode::NotFound),
    ("set_text_limit", ProblemCode::NotFound),
    ("disconnect_texts", ProblemCode::NotFound),
    ("set_my_texts", ProblemCode::NotFound),
    ("disconnect_card_account", ProblemCode::NotFound),
    ("place_card_reader", ProblemCode::ServiceUnavailable),
    ("remove_card_reader", ProblemCode::NotFound),
    ("list_desk_readers", ProblemCode::NotFound),
    ("pay_at_reader", ProblemCode::NotFound),
    ("check_reader", ProblemCode::NotFound),
    ("stop_reader", ProblemCode::NotFound),
    ("finish_connection", ProblemCode::CodeOver),
    ("disconnect_app", ProblemCode::NotFound),
    ("start_checkout", ProblemCode::NotFound),
    ("get_card_form", ProblemCode::NotFound),
    ("show_payment_box", ProblemCode::NeedsSignIn),
    ("start_saved_card", ProblemCode::NeedsSignIn),
    ("open_saved_cards", ProblemCode::NeedsSignIn),
    ("pay_in_box", ProblemCode::NeedsSignIn),
    ("go_on_in_box", ProblemCode::NeedsSignIn),
    ("check_checkout", ProblemCode::NotFound),
    ("leave_checkout", ProblemCode::NotFound),
    ("get_save_card_form", ProblemCode::NotFound),
    ("check_my_cards", ProblemCode::NotFound),
    ("use_my_card", ProblemCode::NotFound),
    ("remove_my_card", ProblemCode::NotFound),
    ("pay_my_bill", ProblemCode::NotFound),
    ("remove_contact", ProblemCode::NotFound),
    ("make_main_contact", ProblemCode::NotFound),
    ("set_guardian", ProblemCode::NotFound),
    ("remove_guardian", ProblemCode::NotFound),
    ("compare_backup", ProblemCode::NotFound),
    ("try_backup", ProblemCode::NotFound),
    ("change_tag", ProblemCode::NotFound),
    ("archive_tag", ProblemCode::NotFound),
    ("tag_person", ProblemCode::NotFound),
    ("change_channel", ProblemCode::NotFound),
    ("set_posting_times", ProblemCode::NotFound),
    ("archive_channel", ProblemCode::NotFound),
    ("change_marketing_plan", ProblemCode::NotFound),
    ("archive_marketing_plan", ProblemCode::NotFound),
    ("change_idea", ProblemCode::NotFound),
    ("archive_idea", ProblemCode::NotFound),
    ("create_posts", ProblemCode::NotFound),
    ("change_post", ProblemCode::NotFound),
    ("ask_post_approval", ProblemCode::NotFound),
    ("approve_post", ProblemCode::NotFound),
    ("send_post_back", ProblemCode::NotFound),
    ("move_post", ProblemCode::NotFound),
    ("cancel_post", ProblemCode::NotFound),
    ("mark_posted", ProblemCode::NotFound),
    ("change_media", ProblemCode::NotFound),
    ("remove_media", ProblemCode::NotFound),
    ("change_short_link", ProblemCode::NotFound),
    ("set_plan_of_code", ProblemCode::NotFound),
    ("list_feed_posts", ProblemCode::NotFound),
    ("create_feed", ProblemCode::NotFound),
    ("change_feed", ProblemCode::NotFound),
    ("hide_feed_post", ProblemCode::NotFound),
    ("change_site", ProblemCode::NotFound),
    ("remove_site", ProblemCode::NotFound),
    ("create_site_key", ProblemCode::NotFound),
    ("end_site_key", ProblemCode::NotFound),
    ("set_site_build", ProblemCode::NotFound),
    ("replace_webhook_secret", ProblemCode::NotFound),
    ("resume_webhook", ProblemCode::NotFound),
    ("remove_webhook", ProblemCode::NotFound),
    ("remove_feed", ProblemCode::NotFound),
    ("show_feed", ProblemCode::NotFound),
    ("change_experiment", ProblemCode::NotFound),
    ("start_experiment", ProblemCode::NotFound),
    ("pause_experiment", ProblemCode::NotFound),
    ("decide_experiment", ProblemCode::NotFound),
    ("cancel_experiment", ProblemCode::NotFound),
    ("sign_out", ProblemCode::NotFound),
    ("get_schedule", ProblemCode::NotFound),
    ("get_office_schedule", ProblemCode::NotFound),
    ("create_session", ProblemCode::NotFound),
    ("change_session", ProblemCode::NotFound),
    ("open_session", ProblemCode::NotFound),
    ("cancel_session", ProblemCode::NotFound),
    ("ask_for_substitute", ProblemCode::NotFound),
    ("answer_substitute", ProblemCode::NotFound),
    ("decide_substitute", ProblemCode::NotFound),
    ("stop_substitute", ProblemCode::NotFound),
    ("get_substitute_rules", ProblemCode::NotFound),
    ("set_substitute_rules", ProblemCode::NotFound),
    ("get_desk_rules", ProblemCode::NotFound),
    ("set_desk_rules", ProblemCode::NotFound),
    ("set_service_teachers", ProblemCode::NotFound),
    ("list_courses", ProblemCode::NotFound),
    ("list_course_runs", ProblemCode::NotFound),
    ("list_course_people", ProblemCode::NotFound),
    ("create_course_run", ProblemCode::NotFound),
    ("change_course_run", ProblemCode::NotFound),
    ("add_course_session", ProblemCode::NotFound),
    ("open_course_run", ProblemCode::NotFound),
    ("cancel_course_run", ProblemCode::NotFound),
    ("leave_course", ProblemCode::NotFound),
    ("list_series", ProblemCode::NotFound),
    ("get_series_reach", ProblemCode::NotFound),
    ("create_series", ProblemCode::NotFound),
    ("change_series", ProblemCode::NotFound),
    ("end_series", ProblemCode::NotFound),
    ("get_change_set", ProblemCode::NotFound),
    ("apply_changes", ProblemCode::NotFound),
    ("refuse_changes", ProblemCode::NotFound),
    ("get_booking_options", ProblemCode::NotFound),
    ("get_fee_terms", ProblemCode::NotFound),
    ("get_late_cost", ProblemCode::NotFound),
    ("book_session", ProblemCode::NotFound),
    ("cancel_booking", ProblemCode::NotFound),
    ("get_my_arrival", ProblemCode::NotFound),
    ("check_myself_in", ProblemCode::NotFound),
    ("list_classes_to_change_to", ProblemCode::NotFound),
    ("change_class", ProblemCode::NotFound),
    ("find_at_desk", ProblemCode::NotFound),
    ("get_roster", ProblemCode::NotFound),
    ("book_for_client", ProblemCode::NotFound),
    ("cancel_for_client", ProblemCode::NotFound),
    ("change_class_for_client", ProblemCode::NotFound),
    ("check_in", ProblemCode::NotFound),
    ("undo_check_in", ProblemCode::NotFound),
    ("mark_no_show", ProblemCode::NotFound),
    ("forgive_booking", ProblemCode::NotFound),
    ("use_pass", ProblemCode::NotFound),
    ("give_pass", ProblemCode::NotFound),
    ("change_pass_visits", ProblemCode::NotFound),
    ("set_pass_end", ProblemCode::NotFound),
    ("freeze_pass", ProblemCode::NotFound),
    ("unfreeze_pass", ProblemCode::NotFound),
    ("end_pass", ProblemCode::NotFound),
    ("start_sale", ProblemCode::NotFound),
    ("pay_sale", ProblemCode::NotFound),
    ("drop_sale", ProblemCode::NotFound),
    ("get_order", ProblemCode::NotFound),
    ("plan_result", ProblemCode::NotFound),
    ("refund_order", ProblemCode::NotFound),
    ("settle_dispute", ProblemCode::NotFound),
    ("change_credit", ProblemCode::NotFound),
    ("get_gift_card_code", ProblemCode::NotFound),
    ("use_gift_card", ProblemCode::UnknownGiftCard),
    ("use_gift_card_for_client", ProblemCode::UnknownGiftCard),
    ("note_money_returned", ProblemCode::NotFound),
    ("freeze_membership", ProblemCode::NotFound),
    ("freeze_my_membership", ProblemCode::NotFound),
    ("unfreeze_membership", ProblemCode::NotFound),
    ("unfreeze_my_membership", ProblemCode::NotFound),
    ("end_membership", ProblemCode::NotFound),
    ("end_my_membership", ProblemCode::NotFound),
    ("keep_membership", ProblemCode::NotFound),
    ("keep_my_membership", ProblemCode::NotFound),
    ("resume_billing", ProblemCode::NotFound),
    ("waive_period", ProblemCode::NotFound),
    ("let_bill_go", ProblemCode::NotFound),
    ("get_booking_rules", ProblemCode::NotFound),
    ("set_booking_rules", ProblemCode::NotFound),
    ("list_free_times", ProblemCode::NotFound),
    ("book_appointment", ProblemCode::NotFound),
    ("move_appointment", ProblemCode::NotFound),
    ("book_appointment_for_client", ProblemCode::NotFound),
    ("move_appointment_for_client", ProblemCode::NotFound),
    ("create_appointment_option", ProblemCode::WrongFields),
    ("change_appointment_option", ProblemCode::NotFound),
    ("archive_appointment_option", ProblemCode::NotFound),
    ("get_bookable_hours", ProblemCode::NotFound),
    ("set_bookable_hours", ProblemCode::NotFound),
    ("set_time_rules", ProblemCode::NotFound),
    ("request_appointment", ProblemCode::NotFound),
    ("accept_offer", ProblemCode::NotFound),
    ("withdraw_request", ProblemCode::NotFound),
    ("answer_request", ProblemCode::NotFound),
    ("list_standing_times", ProblemCode::NotFound),
    ("start_standing_time", ProblemCode::NotFound),
    ("end_standing_time", ProblemCode::NotFound),
    ("remove_my_place", ProblemCode::NotFound),
    ("list_client_places", ProblemCode::NotFound),
    ("add_client_place", ProblemCode::NotFound),
    ("remove_client_place", ProblemCode::NotFound),
    ("set_travel_time", ProblemCode::NotFound),
    ("get_visit_address", ProblemCode::NotFound),
    ("get_my_form", ProblemCode::NotFound),
    ("sign_form", ProblemCode::NotFound),
    ("list_client_forms", ProblemCode::NotFound),
    ("get_client_form", ProblemCode::NotFound),
    ("list_notes", ProblemCode::NotFound),
    ("write_note", ProblemCode::NotFound),
    ("change_note", ProblemCode::NotFound),
    ("remove_note", ProblemCode::NotFound),
    ("compare_records", ProblemCode::NotFound),
    ("join_records", ProblemCode::NotFound),
    ("keep_apart", ProblemCode::NotFound),
    ("note_paper_form", ProblemCode::NotFound),
    ("remove_form_scan", ProblemCode::NotFound),
    ("get_access_asked", ProblemCode::UnknownProgram),
    ("allow_agent", ProblemCode::UnknownProgram),
    ("end_grant", ProblemCode::NotFound),
    ("remove_program", ProblemCode::NotFound),
    // Nobody began one.
    ("list_import_rows", ProblemCode::NotFound),
    ("get_practice", ProblemCode::NotFound),
    ("explain_difference", ProblemCode::NotFound),
    ("start_import", ProblemCode::NotFound),
    ("start_import_file", ProblemCode::NotFound),
    ("set_import_file", ProblemCode::NotFound),
    ("decide_import_names", ProblemCode::NotFound),
    ("run_import", ProblemCode::NotFound),
    ("cut_over", ProblemCode::NotFound),
    ("connect_old_system", ProblemCode::ServiceUnavailable),
    ("disconnect_old_system", ProblemCode::NotFound),
    ("hear_old_system", ProblemCode::NotFound),
    ("make_answer_key", ProblemCode::NotFound),
    ("end_answer_key", ProblemCode::NotFound),
    ("change_flag", ProblemCode::NotFound),
    ("set_flag_state", ProblemCode::NotFound),
    ("set_flag", ProblemCode::NotFound),
    ("remove_flag_segment", ProblemCode::NotFound),
    ("list_in_segment", ProblemCode::NotFound),
    ("plan_flag_change", ProblemCode::NotFound),
    ("approve_flag_plan", ProblemCode::NotFound),
    ("cancel_flag_plan", ProblemCode::NotFound),
    ("create_flag_trigger", ProblemCode::NotFound),
    ("remove_flag_trigger", ProblemCode::NotFound),
    ("connect_with_key", ProblemCode::ServiceUnavailable),
    ("make_move_ticket", ProblemCode::NeedsStrongSignIn),
    ("get_move", ProblemCode::NotFound),
    ("end_move", ProblemCode::NotFound),
];

struct Examples(Vec<String>);

impl Visit for Examples {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.0.push(serde_json::to_string(&Q::example()).unwrap());
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        self.0.push(serde_json::to_string(&C::example()).unwrap());
    }
}

#[test]
fn every_action_has_its_own_name_and_path_and_its_example_runs() {
    let mut examples = Examples(Vec::new());
    actions::visit(&mut examples);
    let actions = actions::all();
    assert_eq!(actions.len(), examples.0.len());
    for (Action { facts, run, .. }, input) in actions.iter().zip(&examples.0) {
        let same =
            |other: &&Action| other.facts.name == facts.name || other.facts.path == facts.path;
        assert_eq!(actions.iter().filter(same).count(), 1, "{}", facts.name);
        let studio = Studio::set_up();
        let sent = Sent {
            input: Input::Json(input),
            idempotency_key: Some(KEY),
        };
        let outcome = run(&studio.store, &studio.ask(&owner(1)), sent);
        let expected = REFUSED.iter().find(|(name, _)| *name == facts.name);
        assert_eq!(
            code(outcome),
            expected.map(|(_, code)| *code),
            "{}",
            facts.name
        );
    }
}

mod mcp {
    use serde_json::{Value, json};

    use super::*;
    use crate::mcp::{Post, Reply, reply};

    fn say(body: &Value, headers: [Option<&str>; 3]) -> (u16, Value) {
        let studio = Studio::set_up();
        let [version, method, name] = headers;
        let body = body.to_string();
        let post = Post {
            version,
            method,
            name,
            body: &body,
        };
        let Reply { status, body, .. } = reply(&studio.store, &studio.ask(&Actor::Visitor), post);
        let body = body.map(|body| serde_json::from_str(&body).unwrap());
        (status, body.unwrap_or_default())
    }

    fn request(method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
    }

    const NOW: Option<&str> = Some("2026-07-28");

    #[test]
    fn a_tool_gives_the_same_answer_as_the_api() {
        let call = request("tools/call", json!({ "name": "get_instance" }));
        let headers = [NOW, Some("tools/call"), Some("get_instance")];
        let (status, body) = say(&call, headers);
        assert_eq!((status, &body["id"]), (200, &json!(7)));
        assert_eq!(body["result"]["isError"], json!(false));
        let data = &body["result"]["structuredContent"];
        assert_eq!(data["name"], json!("Harbour Yoga"));
    }

    #[test]
    fn a_problem_is_an_answer_the_agent_can_read() {
        let arguments = json!({ "name": "get_instance", "arguments": { "no": "such" } });
        let headers = [NOW, Some("tools/call"), Some("get_instance")];
        let (status, body) = say(&request("tools/call", arguments), headers);
        assert_eq!((status, &body["result"]["isError"]), (200, &json!(true)));
        let text = body["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("unreadable_request"));
    }

    /// The log and the alerts go by the cause, and the agent knows only the reference to it.
    #[test]
    fn what_broke_comes_with_the_reference_that_the_agent_was_told() {
        let studio = Studio::set_up();
        studio.script("ALTER TABLE company RENAME TO gone");
        let ask = studio.ask(&Actor::Visitor);
        for body in [
            request("tools/call", json!({ "name": "get_instance" })),
            json!({
                "jsonrpc": "2.0", "id": 7, "method": "tools/call",
                "params": { "name": "run_action", "arguments": { "name": "get_instance" } },
            }),
        ] {
            let is_new = body["params"]["_meta"].is_object();
            let post = Post {
                version: NOW.filter(|_| is_new),
                method: Some("tools/call"),
                name: Some("get_instance"),
                body: &body.to_string(),
            };
            let Reply {
                status,
                body,
                fault,
            } = reply(&studio.store, &ask, post);
            let fault = fault.unwrap();
            let told: Value = serde_json::from_str(&body.unwrap()).unwrap();
            let told = told["result"]["content"][0]["text"].as_str().unwrap();
            let told: Value = serde_json::from_str(told).unwrap();
            assert_eq!(status, 200);
            assert_eq!(told["code"], json!("unavailable"));
            assert_eq!(told["reference"], json!(fault.reference));
            assert!(!told.to_string().contains(&fault.cause.to_string()));
        }
    }

    #[test]
    fn what_only_a_person_may_do_is_no_tool() {
        let (_, body) = say(
            &request("tools/list", json!({})),
            [NOW, Some("tools/list"), None],
        );
        let tools = body["result"]["tools"].as_array().unwrap();
        assert_eq!(tools[0]["name"], json!("get_instance"));
        assert!(tools.iter().all(|tool| tool["name"] != "change_company"));
        let call = request("tools/call", json!({ "name": "change_company" }));
        let headers = [NOW, Some("tools/call"), Some("change_company")];
        assert_eq!(say(&call, headers).1["error"]["code"], json!(-32602));
    }

    #[test]
    fn a_header_that_says_something_else_is_refused() {
        let call = request("tools/call", json!({ "name": "get_instance" }));
        for headers in [
            [None, Some("tools/call"), Some("get_instance")],
            [NOW, Some("tools/list"), Some("get_instance")],
            [NOW, Some("tools/call"), Some("another")],
            [NOW, Some("tools/call"), None],
        ] {
            let (status, body) = say(&call, headers);
            assert_eq!((status, &body["error"]["code"]), (400, &json!(-32020)));
        }
    }

    #[test]
    fn the_version_before_is_greeted_and_gets_the_tools() {
        let old = |method: &str| json!({ "jsonrpc": "2.0", "id": 1, "method": method });
        let (_, hello) = say(&old("initialize"), [None; 3]);
        assert_eq!(hello["result"]["protocolVersion"], json!("2025-11-25"));
        let (_, tools) = say(&old("tools/list"), [Some("2025-11-25"), None, None]);
        assert!(tools["result"]["tools"].is_array());
        let (status, none) = say(&old("no/such"), [Some("2025-11-25"), None, None]);
        assert_eq!((status, &none["error"]["code"]), (200, &json!(-32601)));
        let notice = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert_eq!(say(&notice, [None; 3]), (202, Value::Null));
    }
}
