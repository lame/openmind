//! The page behind an email that sent itself: whoever has the link answers, takes what it offers once,
//! or gets their emails in another language.

use std::sync::atomic::{AtomicU32, Ordering};

use openmind_contract::auto_emails::{
    AnswerLetter, Answers, LetterGives, LetterPage, ListAnswers, LookAtLetter, SetLetterLanguage,
    TakeOffer,
};

use openmind_contract::team::{CreateRole, GiveRole, RoleChoice, RoleCreated};
use openmind_core::access::Permission;
use openmind_core::auto_email::page_token;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Store;

use super::*;

/// Each press is one of its own.
static PRESSED: AtomicU32 = AtomicU32::new(0);

type Letters = BTreeMap<String, AutoLetter>;

const HOPE: &str = "Time for myself";

impl Office {
    /// Someone without a session, at the time of the office.
    fn opens<C: Command + serde::Serialize>(&self, command: &C) -> Outcome {
        let sent = serde_json::to_string(command).unwrap();
        let press = PRESSED.fetch_add(1, Ordering::Relaxed);
        let key = format!("pressed-on-the-page-{press}");
        let sent = Sent {
            input: Input::Json(&sent),
            idempotency_key: Some(&key),
        };
        let mut ask = self.studio.ask(&Actor::Visitor);
        ask.now = self.now;
        execute::<C>(&self.studio.store, &ask, sent)
    }

    fn page(&self, token: &str) -> Outcome {
        let input = format!("token={token}");
        let sent = Sent {
            input: Input::Pairs(&input),
            idempotency_key: None,
        };
        let mut ask = self.studio.ask(&Actor::Visitor);
        ask.now = self.now;
        crate::run::answer::<LookAtLetter>(&self.studio.store, &ask, sent)
    }

    fn sees_page(&self, token: &str) -> LetterPage {
        read(self.page(token))
    }

    fn takes(&self, token: &str) -> Outcome {
        self.opens(&TakeOffer {
            token: token.to_owned(),
        })
    }

    fn says(&self, token: &str, answer: &str, note: &str) -> Outcome {
        self.opens(&AnswerLetter {
            token: token.to_owned(),
            answer: answer.to_owned(),
            note: note.to_owned(),
        })
    }

    fn reads_answers_of(&self, person: u8) -> Vec<(String, Option<String>)> {
        let input = format!("person_id={}", id::<openmind_core::id::Person>(person));
        let sent = Sent {
            input: Input::Pairs(&input),
            idempotency_key: None,
        };
        let answers: Answers = read(self.ask::<ListAnswers>(ANA, sent));
        let items = answers.items.into_iter();
        items.map(|item| (item.answer, item.note)).collect()
    }

    /// Among all clients, of whom only Kai can have one here.
    fn passes_given(&self) -> i64 {
        self.studio.count(
            "SELECT count(*) AS n FROM entitlements
             WHERE source = 'courtesy' AND person_id = 'per_000000000b0000000000000000'",
        )
    }

    fn offers_more_days(&self) {
        let more = Some(AutoOffer::MoreDays { days: 1 });
        for occasion in [Occasion::PassEndsSoon, Occasion::PassEndsLast] {
            assert!(self.offers_with(occasion, more.clone()).is_ok());
            assert!(self.turns(ANA, occasion, true).is_ok());
        }
    }

    fn only_email(&self) -> Id<openmind_core::id::AutoEmail> {
        let sql = "SELECT auto_email_id FROM auto_email_people";
        let found = self
            .studio
            .store
            .0
            .look(|tx| tx.rows(sql, &[], |row| row.text("auto_email_id")));
        found.unwrap()[0].parse().unwrap()
    }

    fn days_later(&mut self, days: i64) {
        let days = SignedDuration::from_hours(days.checked_mul(24).unwrap());
        self.now = self.now.checked_add(days).unwrap();
    }
}

/// What the link to the page in the only email to someone carries.
pub(super) fn page_of(mail: &Mailbox, name: &str) -> String {
    let sent = mail.marketing.borrow();
    let mut own = sent.iter().filter(|one| one.to.as_str().starts_with(name));
    let text = &own.next_back().unwrap().text;
    let (_, rest) = text.split_once("https://studio.example/hello/").unwrap();
    rest.split_whitespace().next().unwrap().to_owned()
}

fn speaks_spanish_too(office: &Office) {
    office.studio.script(
        "UPDATE studios SET locale = 'es-US' WHERE studio_id <> 'stu_00000000010000000000000000'",
    );
}

/// Kai agreed to news and came last a hundred days ago.
fn after_long() -> (Office, Mailbox) {
    let office = studio();
    office.agrees(KAI, true);
    office.came(KAI, &[95]);
    office.turns_all_on();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail), pairs(&[("kai", "A class on us, Kai")]));
    (office, mail)
}

#[test]
fn a_free_class_is_taken_once_by_whom_it_was_sent_to() {
    let (office, mail) = after_long();
    let token = page_of(&mail, "kai");
    let offer = office.sees_page(&token).offer.unwrap();
    assert!(!offer.is_taken);
    let LetterGives::FreeClass { name, .. } = offer.gives else {
        panic!("not a class");
    };
    assert_eq!(name["en"], "One class");
    // To look changes nothing.
    assert_eq!(office.passes_given(), 0);
    assert!(office.takes(&token).is_ok());
    assert!(office.takes(&token).is_ok());
    assert_eq!(office.passes_given(), 1);
    assert!(office.sees_page(&token).offer.unwrap().is_taken);
    assert_eq!(office.by_themselves(Occasion::FreeClass).taken, 1);
    let forged = token.replace('0', "1");
    assert_eq!(code(office.takes(&forged)), ProblemCode::NotFound);
}

#[test]
fn a_promise_lasts_thirty_days_whatever_the_studio_changes() {
    let (mut office, mail) = after_long();
    let token = page_of(&mail, "kai");
    office.studio.script(
        r#"INSERT INTO products SELECT 'prd_00000000020000000000000000', merchant_id, kind,
             '{"en":{"name":"Another"}}', terms_json, digital, client_level_id, tax_rate_id, on_sale, 1, NULL
           FROM products"#,
    );
    let other = AutoOffer::FreeClass { product_id: id(2) };
    assert!(office.offers_with(Occasion::FreeClass, Some(other)).is_ok());
    office.days_later(31);
    assert_eq!(office.sees_page(&token).offer, None);
    assert_eq!(code(office.takes(&token)), ProblemCode::WrongMoment);
    office.days_later(-1);
    assert!(office.takes(&token).is_ok());
    let promised = "SELECT count(*) AS n FROM entitlements WHERE source = 'courtesy'
       AND product_id = 'prd_00000000010000000000000000'";
    assert_eq!(
        (office.passes_given(), office.studio.count(promised)),
        (1, 1)
    );
}

/// It may have arrived the first time, so its reader may have taken the class before the second.
#[test]
fn an_email_that_is_sent_again_gives_nothing_twice() {
    let office = studio();
    office.agrees(KAI, true);
    office.came(KAI, &[95]);
    office.turns_all_on();
    let mail = Mailbox::default();
    let unsure = Written::Maybe(fault(FaultKind::Down));
    mail.outcomes.borrow_mut().push_back(unsure);
    office.writes_what_is_due(&mail);
    let email = office.only_email();
    let token = page_token(&office.studio.ask(&Actor::Visitor).secrets.root, &email);
    assert!(office.takes(&token).is_ok());
    office.post_in(30, &mail);
    assert_eq!(page_of(&mail, "kai"), token);
    assert!(office.sees_page(&token).offer.unwrap().is_taken);
    assert!(office.takes(&token).is_ok());
    assert_eq!(office.passes_given(), 1);
}

#[test]
fn nothing_is_given_where_the_old_system_still_counts_or_to_who_is_gone() {
    let (office, mail) = after_long();
    let token = page_of(&mail, "kai");
    office
        .studio
        .script("UPDATE merchants SET state = 'paused'");
    assert_eq!(code(office.takes(&token)), ProblemCode::NotLive);
    office.studio.script(
        "UPDATE merchants SET state = 'live';
         INSERT INTO merchant_lines (merchant_id, line, live_from_at)
         VALUES ('mer_00000000010000000000000000', 'classes', NULL)",
    );
    assert_eq!(code(office.takes(&token)), ProblemCode::NotLive);
    office.studio.script("DELETE FROM merchant_lines");
    office
        .studio
        .script("UPDATE people SET state = 'archived' WHERE given_name = 'Kai'");
    assert_eq!(code(office.takes(&token)), ProblemCode::NotFound);
    assert_eq!(office.passes_given(), 0);
}

#[test]
fn a_product_that_is_promised_stays_what_it_is() {
    let (office, _mail) = after_long();
    let is_kept = |office: &Office| -> Result<bool, DbFault> {
        let mut found = Ok(false);
        let store = &office.studio.store;
        store.look(&mut |repos| {
            found = repos.products().is_sold(&id(1), office.now);
            Ok(())
        })?;
        found
    };
    assert_eq!(is_kept(&office), Ok(true));
    office
        .studio
        .script("DELETE FROM auto_email_promises; UPDATE auto_emails SET is_on = 0");
    assert_eq!(is_kept(&office), Ok(false));
}

#[test]
fn more_time_that_was_taken_is_not_offered_again() {
    let mut office = studio();
    office.holds_a_pass(HAL, 20);
    office.offers_more_days();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert!(office.takes(&page_of(&mail, "hal")).is_ok());
    office.days_later(15);
    office.writes_what_is_due(&mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].text.contains("Agrega 1 día"));
    assert!(!sent[1].text.contains("Agrega 1 día"));
}

#[test]
fn a_gift_that_was_taken_off_the_list_is_promised_to_nobody() {
    let office = studio();
    office.agrees(KAI, true);
    office.came(KAI, &[95]);
    office.turns_all_on();
    office.studio.script("UPDATE products SET archived_at = 1");
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
}

#[test]
fn a_pass_lasts_longer_once_whichever_email_it_was_asked_in() {
    let mut office = studio();
    office.holds_a_pass(HAL, 20);
    office.offers_more_days();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    let first = page_of(&mail, "hal");
    office.days_later(14);
    office.writes_what_is_due(&mail);
    let last = page_of(&mail, "hal");
    assert_ne!(first, last);
    assert!(mail.marketing.borrow()[1].text.contains("Agrega 1 día"));
    let ends_on = |token: &str| {
        let offer = office.sees_page(token).offer.unwrap();
        match offer.gives {
            LetterGives::MoreDays { ends_on, .. } => (ends_on.to_string(), offer.is_taken),
            LetterGives::FreeClass { .. } => panic!("not a pass"),
        }
    };
    assert_eq!(ends_on(&last), ("2027-01-25".to_owned(), false));
    assert!(office.takes(&last).is_ok());
    assert!(office.takes(&first).is_ok());
    assert_eq!(ends_on(&first), ("2027-01-26".to_owned(), true));
}

/// Ida came for the first time, and the company speaks Spanish too.
fn after_the_first_visit() -> (Office, Mailbox) {
    let office = studio();
    office.came(IDA, &[1]);
    office.turns_all_on();
    speaks_spanish_too(&office);
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    (office, mail)
}

#[test]
fn a_reader_chooses_the_language_of_all_emails() {
    let (office, mail) = after_the_first_visit();
    let token = page_of(&mail, "ida");
    assert!(mail.marketing.borrow()[0].text.starts_with("En español: "));
    let page = office.sees_page(&token);
    assert_eq!(page.answers[0], HOPE);
    assert_eq!((page.is_answered, page.offer), (false, None));
    let other = SetLetterLanguage {
        token: token.clone(),
        language: "es-US".to_owned(),
    };
    assert!(office.opens(&other).is_ok());
    let page = office.sees_page(&token);
    assert_eq!(page.language, "es-US");
    assert_eq!(page.answers[0], "Tiempo para mí");
}

#[test]
fn an_answer_reaches_the_studio_in_its_own_words() {
    let (mut office, mail) = after_the_first_visit();
    let token = page_of(&mail, "ida");
    let unknown = office.says(&token, "Whatever", "");
    assert_eq!(wrong_fields(unknown), ["answer"]);
    assert!(office.says(&token, "Otra cosa", "").is_ok());
    assert!(
        office
            .says(&token, "Tiempo para mí", " Y silencio ")
            .is_ok()
    );
    let said = (HOPE.to_owned(), Some("Y silencio".to_owned()));
    assert_eq!(office.reads_answers_of(IDA), [said]);
    let answered = office.by_themselves(Occasion::FirstVisit).answered;
    assert_eq!(answered.len(), 1);
    assert_eq!((answered[0].answer.as_str(), answered[0].count), (HOPE, 1));
    office.days_later(91);
    assert_eq!(
        code(office.says(&token, HOPE, "")),
        ProblemCode::WrongMoment
    );
}

#[test]
fn a_language_the_company_does_not_speak_is_refused() {
    let (office, mail) = after_long();
    let other = SetLetterLanguage {
        token: page_of(&mail, "kai"),
        language: "fr".to_owned(),
    };
    assert_eq!(wrong_fields(office.opens(&other)), ["language"]);
}

#[test]
fn each_email_offers_only_what_belongs_to_it() {
    let office = studio();
    let more = |days| Some(AutoOffer::MoreDays { days });
    let elsewhere = AutoOffer::FreeClass { product_id: id(2) };
    for (occasion, offer) in [
        (Occasion::FirstVisit, Some(gift())),
        (Occasion::PassEndsSoon, Some(gift())),
        (Occasion::PassEndsSoon, more(0)),
        (Occasion::StayedAway, more(7)),
        (Occasion::FreeClass, more(7)),
        (Occasion::FreeClass, None),
        (Occasion::FreeClass, Some(elsewhere)),
    ] {
        let outcome = office.offers_with(occasion, offer);
        assert_eq!(wrong_fields(outcome), ["offer"], "{occasion:?}");
    }
}

#[test]
fn answers_are_the_same_in_each_language_and_only_where_one_asks() {
    let office = studio();
    let changed = |occasion, change: &dyn Fn(&mut Letters)| {
        let now = office.by_themselves(occasion);
        let mut letters = now.letters;
        change(&mut letters);
        let change = ChangeAutoEmail {
            studio_id: id(1),
            occasion,
            number: now.number,
            link: None,
            letters,
            pictures: now.pictures,
            offer: None,
            version: now.version,
        };
        office.act(BO, &change)
    };
    let one_less = changed(Occasion::FirstVisit, &|letters| {
        letters.get_mut("es").unwrap().answers.pop();
    });
    assert_eq!(wrong_fields(one_less), ["letters.answers"]);
    let twice = changed(Occasion::FirstVisit, &|letters| {
        for letter in letters.values_mut() {
            letter.answers = vec!["A".to_owned(), "A ".to_owned()];
        }
    });
    assert_eq!(wrong_fields(twice), ["letters.answers"; 2]);
    let asks = changed(Occasion::PassEndsSoon, &|letters| {
        for letter in letters.values_mut() {
            letter.answers = vec!["A".to_owned()];
        }
    });
    assert_eq!(wrong_fields(asks), ["letters.answers"; 2]);
}

#[test]
fn only_who_may_give_passes_turns_on_what_gives_something_away() {
    let office = studio();
    let role = CreateRole {
        permissions: [Permission::MarketingEdit, Permission::MarketingApprove].into(),
        ..CreateRole::example()
    };
    let made: RoleCreated = read(office.act(ANA, &role));
    let given = GiveRole {
        person_id: id(CY),
        role: RoleChoice::Custom {
            custom_role_id: made.custom_role_id,
        },
        studio_id: None,
        email: None,
    };
    assert!(office.gives(ANA, given).is_ok());
    assert!(
        office
            .offers_with(Occasion::FreeClass, Some(gift()))
            .is_ok()
    );
    let free = office.turns(CY, Occasion::FreeClass, true);
    assert_eq!(code(free), ProblemCode::NotAllowed);
    assert!(office.turns(CY, Occasion::FirstVisit, true).is_ok());
}
