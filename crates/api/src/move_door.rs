//! The upkeep door of a new side: begin, rehearse, go, standing, call-off and forget.

use jiff::Timestamp;
use openmind_app::moving::new::World;
use openmind_app::moving::{door, email_code, test_email};
use openmind_contract::moving::{MoveBegin, MoveGo, MoveRehearse, OldOrNew};
use openmind_contract::problem::ProblemCode;
use openmind_core::contact::Email;
use openmind_core::keys::{Purpose, RootKey, hex, same};
use openmind_core::moving::{NewSide, NewState, No, is_good_origin};
use openmind_core::secret::Secret;
use openmind_core::variable::{Values, Variable};
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::{Clock, Entropy};
use openmind_ports::backups::Replacer;
use openmind_ports::database::DbFault;
use openmind_ports::messages::{MessageSender, OutgoingMessage};
use openmind_ports::moving::{OldFault, OldInstances};
use openmind_ports::repos::Store;
use openmind_ports::service::Written;
use openmind_store::repos::SqlStore;
use worker::{Method, Request, Response, Result};

use crate::company_store::CompanyStore;
use crate::routes;
use crate::settings;
use crate::variables::Loaded;

const MOST_CODE_TRIES: u32 = 5;

fn trouble(fault: &DbFault) -> Result<Response> {
    worker::console_error!("move: {fault}");
    routes::problem(ProblemCode::Unavailable)
}

fn json<T: serde::Serialize>(value: &T) -> Result<Response> {
    routes::json(200, serde_json::to_string(value)?)
}

fn refused_word(word: &str) -> Result<Response> {
    crate::moving::failed(openmind_app::moving::old::reason(word).into())
}

fn refused_no(no: No) -> Result<Response> {
    refused_word(door::word_of(no))
}

fn claim_of(root: &RootKey, side: &NewSide) -> Option<Secret> {
    root.open(Purpose::MoveClaim, "", &side.claim_sealed).ok()
}

fn find(store: &SqlStore<DurableDatabase>) -> Result<std::result::Result<NewSide, Response>> {
    match door::current(store) {
        Ok(Some(side)) => Ok(Ok(side)),
        Ok(None) => Ok(Err(routes::problem(ProblemCode::NotFound)?)),
        Err(fault) => Ok(Err(trouble(&fault)?)),
    }
}

fn has_company(store: &SqlStore<DurableDatabase>) -> Result<std::result::Result<bool, Response>> {
    let mut has = false;
    let looked = store.look(&mut |repos| {
        has = repos.company().get()?.is_some();
        Ok(())
    });
    match looked {
        Ok(()) => Ok(Ok(has)),
        Err(fault) => Ok(Err(trouble(&fault)?)),
    }
}

fn values_with_email(variables: &Values, address: &str) -> Values {
    variables
        .iter()
        .filter(|(variable, _)| *variable != Variable::EmailFrom)
        .map(|(variable, value)| (variable, value.clone()))
        .chain(std::iter::once((
            Variable::EmailFrom,
            Secret::new(address.to_owned()),
        )))
        .collect()
}

pub(crate) async fn answer(
    company: &CompanyStore,
    mut request: Request,
    what: &str,
) -> Result<Response> {
    if settings::is_try_out(&company.env) || settings::for_tests(&company.env).is_some() {
        return routes::problem(ProblemCode::NotFound);
    }
    match (request.method(), what) {
        (Method::Post, "begin") => begin(company, &mut request).await,
        (Method::Post, "rehearse") => rehearse(company, &mut request).await,
        (Method::Post, "go") => go(company, &mut request).await,
        (Method::Get, "standing") => standing(company),
        (Method::Post, "call-off") => call_off(company).await,
        (Method::Post, "forget") => forget(company),
        _ => routes::problem(ProblemCode::NotFound),
    }
}

fn is_same_begin(root: &RootKey, side: &NewSide, asked: &MoveBegin) -> bool {
    if side.from != asked.from || side.address != asked.address {
        return false;
    }
    let Some(claim) = claim_of(root, side) else {
        return false;
    };
    same(claim.reveal().as_bytes(), asked.claim.0.reveal().as_bytes())
}

fn handle_old_refusal(
    store: &SqlStore<DurableDatabase>,
    refusal: &openmind_ports::moving::OldRefusal,
) -> Result<Response> {
    if let Err(fault) = door::forget(store) {
        return trouble(&fault);
    }
    refused_word(&refusal.word())
}

async fn same_begin(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    root: &RootKey,
    side: NewSide,
) -> Result<Response> {
    if side.state != NewState::Ready {
        return json(&door::standing_of(&side));
    }
    let Some(claim) = claim_of(root, &side) else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let old = company.old_sides.at(&side.from, &claim);
    match old.state().await {
        Ok(_) => json(&door::standing_of(&side)),
        Err(OldFault::Refused(refusal)) => handle_old_refusal(store, &refusal),
        Err(OldFault::Service(_)) => routes::problem(ProblemCode::ServiceUnavailable),
    }
}

fn addresses_fit(asked: &MoveBegin, origin: &str) -> bool {
    if !is_good_origin(&asked.from)
        || !is_good_origin(&asked.address)
        || asked.from == asked.address
        || asked.from == origin
    {
        return false;
    }
    let is_public = origin.parse::<openmind_core::site::Origin>().is_ok();
    !is_public || origin == asked.address
}

async fn tell_begun(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    fresh: &NewSide,
    asked: &MoveBegin,
) -> Result<Response> {
    let old = company.old_sides.at(&asked.from, &asked.claim.0);
    match old.state().await {
        Ok(_) => json(&door::standing_of(fresh)),
        Err(OldFault::Refused(refusal)) => handle_old_refusal(store, &refusal),
        Err(OldFault::Service(_)) => routes::problem(ProblemCode::ServiceUnavailable),
    }
}

async fn begin_existing(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    root: &RootKey,
    asked: &MoveBegin,
) -> Result<Option<Response>, worker::Error> {
    let existing = match door::current(store) {
        Ok(found) => found,
        Err(fault) => return Ok(Some(trouble(&fault)?)),
    };
    if let Some(side) = &existing
        && is_same_begin(root, side, asked)
    {
        return Ok(Some(same_begin(company, store, root, side.clone()).await?));
    }
    if existing.is_some() {
        return Ok(Some(refused_word("already_moving")?));
    }
    Ok(None)
}

fn not_empty(store: &SqlStore<DurableDatabase>) -> Result<Option<Response>, worker::Error> {
    match has_company(store)? {
        Ok(true) => Ok(Some(refused_word("not_empty")?)),
        Ok(false) => Ok(None),
        Err(response) => Ok(Some(response)),
    }
}

fn seal_claim(root: &RootKey, asked: &MoveBegin) -> Result<String, ProblemCode> {
    let mut nonce = [0_u8; openmind_core::keys::NONCE_BYTES];
    WorkerEntropy.fill(&mut nonce);
    root.seal(Purpose::MoveClaim, "", &asked.claim.0, nonce)
        .map_err(|_| ProblemCode::Unavailable)
}

async fn begin(company: &CompanyStore, request: &mut Request) -> Result<Response> {
    let Some(root) = settings::root(&company.env) else {
        return routes::problem(ProblemCode::NotSetUp);
    };
    let Some(asked) = crate::moving::body::<MoveBegin>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    let origin = request.url()?.origin().ascii_serialization();
    if !addresses_fit(&asked, &origin) {
        return refused_word("wrong_address");
    }
    let Ok(store) = &company.store else {
        return routes::problem(ProblemCode::Unavailable);
    };
    if let Some(response) = begin_existing(company, store, &root, &asked).await? {
        return Ok(response);
    }
    if let Some(response) = not_empty(store)? {
        return Ok(response);
    }
    let now = WorkerClock.now();
    let Ok(sealed) = seal_claim(&root, &asked) else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let fresh = NewSide::begin(asked.from.clone(), asked.address.clone(), sealed, now);
    if let Err(fault) = door::begin(store, &fresh, now) {
        return trouble(&fault);
    }
    tell_begun(company, store, &fresh, &asked).await
}

async fn send_test_mail(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    root: &RootKey,
    (side, address): (NewSide, String),
    now: Timestamp,
) -> Result<Response> {
    let Some(claim) = claim_of(root, &side) else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let old = company.old_sides.at(&side.from, &claim);
    let state = match old.state().await {
        Ok(state) => state,
        Err(OldFault::Refused(refusal)) => return refused_word(&refusal.word()),
        Err(OldFault::Service(_)) => return routes::problem(ProblemCode::ServiceUnavailable),
    };
    let Some(to_text) = state.email_to else {
        return routes::problem(ProblemCode::ServiceUnavailable);
    };
    let Ok(to) = to_text.parse::<Email>() else {
        return routes::problem(ProblemCode::ServiceUnavailable);
    };
    let code = email_code(&WorkerEntropy);
    let hash = root.mark_text(Purpose::MoveEmailCode, &code);
    let next = match side.rehearse(Some(address.clone()), Some(hash), now) {
        Ok(next) => next,
        Err(no) => return refused_no(no),
    };
    let (subject, text) = test_email(state.locale.as_deref().unwrap_or("en"), &code);
    let Ok(with) = company.in_use.now(store).await else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let values = values_with_email(&with.secrets.variables, &address);
    let mail = settings::messages(&company.env, &values, None);
    let message = OutgoingMessage {
        to,
        subject,
        text,
        calendar: None,
    };
    if mail.send(&message).await != Written::Done(()) {
        return routes::problem(ProblemCode::ServiceUnavailable);
    }
    if let Err(fault) = door::save(store, &next, now) {
        return trouble(&fault);
    }
    company.wake_soon().await?;
    json(&door::standing_of(&next))
}

async fn rehearse(company: &CompanyStore, request: &mut Request) -> Result<Response> {
    let Some(root) = settings::root(&company.env) else {
        return routes::problem(ProblemCode::NotSetUp);
    };
    let Some(asked) = crate::moving::body::<MoveRehearse>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    let Ok(store) = &company.store else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let side = match find(store)? {
        Ok(side) => side,
        Err(response) => return Ok(response),
    };
    if !matches!(side.state, NewState::Ready | NewState::Rehearsed) {
        return refused_word("over");
    }
    let now = WorkerClock.now();
    let email = match &asked.email_from {
        Some(text) => match Variable::EmailFrom.read(text) {
            Some(value) => Some(value.reveal().to_owned()),
            None => return refused_word("wrong_email"),
        },
        None => None,
    };
    if let Some(address) = email {
        return send_test_mail(company, store, &root, (side, address), now).await;
    }
    let next = match side.rehearse(None, None, now) {
        Ok(next) => next,
        Err(no) => return refused_no(no),
    };
    if let Err(fault) = door::save(store, &next, now) {
        return trouble(&fault);
    }
    company.wake_soon().await?;
    json(&door::standing_of(&next))
}

fn confirm(
    store: &SqlStore<DurableDatabase>,
    root: &RootKey,
    side: NewSide,
    code: Option<&str>,
    now: Timestamp,
) -> Result<std::result::Result<NewSide, Response>> {
    if side.email_from.is_none() {
        return Ok(Ok(side));
    }
    if side.email_code_tries >= MOST_CODE_TRIES {
        return Ok(Err(routes::problem(ProblemCode::CodeOver)?));
    }
    let Some(code) = code else {
        return Ok(Err(routes::problem(ProblemCode::WrongCode)?));
    };
    let hash = root.mark_text(Purpose::MoveEmailCode, code);
    let Some(expected) = &side.email_code_hash else {
        return Ok(Err(routes::problem(ProblemCode::WrongCode)?));
    };
    if !same(expected.as_bytes(), hash.as_bytes()) {
        let next = side.note_wrong_email_code(now);
        if let Err(fault) = door::save(store, &next, now) {
            return Ok(Err(trouble(&fault)?));
        }
        return Ok(Err(routes::problem(ProblemCode::WrongCode)?));
    }
    match side.confirm_email(&hash, now) {
        Ok(next) => Ok(Ok(next)),
        Err(_) => Ok(Err(routes::problem(ProblemCode::WrongCode)?)),
    }
}

async fn go(company: &CompanyStore, request: &mut Request) -> Result<Response> {
    let Some(root) = settings::root(&company.env) else {
        return routes::problem(ProblemCode::NotSetUp);
    };
    let Some(asked) = crate::moving::body::<MoveGo>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    let Ok(store) = &company.store else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let side = match find(store)? {
        Ok(side) => side,
        Err(response) => return Ok(response),
    };
    let now = WorkerClock.now();
    let side = match confirm(store, &root, side, asked.email_code.as_deref(), now)? {
        Ok(side) => side,
        Err(response) => return Ok(response),
    };
    let mut bytes = [0_u8; 16];
    WorkerEntropy.fill(&mut bytes);
    let number = hex(&bytes);
    let next = match side.go(number, now) {
        Ok(next) => next,
        Err(no) => return refused_no(no),
    };
    if let Err(fault) = door::save(store, &next, now) {
        return trouble(&fault);
    }
    company.wake_soon().await?;
    json(&door::standing_of(&next))
}

fn standing(company: &CompanyStore) -> Result<Response> {
    let Ok(store) = &company.store else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let side = match find(store)? {
        Ok(side) => side,
        Err(response) => return Ok(response),
    };
    json(&door::standing_of(&side))
}

async fn call_off(company: &CompanyStore) -> Result<Response> {
    let Ok(store) = &company.store else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let side = match find(store)? {
        Ok(side) => side,
        Err(response) => return Ok(response),
    };
    let now = WorkerClock.now();
    let call = match door::call_off(&side, now) {
        Ok(call) => call,
        Err(fault) => return trouble(&fault),
    };
    let owed = matches!(&call, door::CallOff::Owing(_));
    match call {
        door::CallOff::NotThere => refused_word("not_there"),
        door::CallOff::Failed(next) | door::CallOff::Owing(next) => {
            if let Err(fault) = door::save(store, &next, now) {
                return trouble(&fault);
            }
            if owed {
                company.wake_soon().await?;
            }
            json(&door::standing_of(&next))
        }
        door::CallOff::Arrived => call_off_arrived(company, store, side, now).await,
    }
}

fn throw_away_called_off(
    store: &SqlStore<DurableDatabase>,
    side: &NewSide,
    now: Timestamp,
) -> Result<Response> {
    let next = match door::failed(side, openmind_core::moving::MoveFault::CalledOff, now) {
        Ok(next) => next,
        Err(fault) => return trouble(&fault),
    };
    if let Err(fault) = store.throw_away(now, &next) {
        return trouble(&fault);
    }
    json(&door::standing_of(&next))
}

async fn old_still_works(company: &CompanyStore, root: &RootKey, side: &NewSide) -> bool {
    crate::standing::proven_answer(company, root, (&side.address, &side.from))
        .await
        .is_some_and(|stands| stands == OldOrNew::Works)
}

async fn call_off_arrived(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    side: NewSide,
    now: Timestamp,
) -> Result<Response> {
    let Some(root) = settings::root(&company.env) else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let Some(claim) = claim_of(&root, &side) else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let Some(number) = side.stop_number.as_deref() else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let old = company.old_sides.at(&side.from, &claim);
    match old.let_go(number).await {
        Ok(()) => throw_away_called_off(store, &side, now),
        Err(OldFault::Refused(refusal)) => {
            let word = refusal.word();
            if word == "not_found" && old_still_works(company, &root, &side).await {
                return throw_away_called_off(store, &side, now);
            }
            if word == "moved" {
                refused_word("gave_over")
            } else {
                refused_word(&word)
            }
        }
        Err(OldFault::Service(_)) => routes::problem(ProblemCode::ServiceUnavailable),
    }
}

fn forget(company: &CompanyStore) -> Result<Response> {
    let Ok(store) = &company.store else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let side = match find(store)? {
        Ok(side) => side,
        Err(response) => return Ok(response),
    };
    if side.let_go_owed {
        return refused_word("let_go_owed");
    }
    if !door::can_be_forgotten(&side) {
        return refused_word("over");
    }
    if let Err(fault) = door::forget(store) {
        return trouble(&fault);
    }
    routes::json(200, "{}".to_owned())
}

/// What the engine of the new side works with.
pub(crate) fn world<'a>(
    company: &'a CompanyStore,
    store: &'a SqlStore<DurableDatabase>,
    with: &'a Loaded,
) -> World<'a> {
    World {
        store,
        copier: store,
        archive: company.archive(),
        ours: company.archive(),
        trial: &company.trial,
        replacer: store,
        old_sides: &company.old_sides,
        root: &with.secrets.root,
        ids: &IDS,
        entropy: &WorkerEntropy,
        clock: &WorkerClock,
    }
}

pub(crate) async fn run_engine(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    with: &Loaded,
    now: Timestamp,
) -> std::result::Result<Option<Timestamp>, DbFault> {
    let world = world(company, store, with);
    openmind_app::moving::new::run(&world, now).await
}

pub(crate) fn has_move(store: &SqlStore<DurableDatabase>) -> std::result::Result<bool, DbFault> {
    let mut has = false;
    store.look(&mut |repos| {
        has = repos.moves().current()?.is_some();
        Ok(())
    })?;
    Ok(has)
}

#[cfg(test)]
mod tests {
    use openmind_contract::sign_in::Token;

    use super::*;

    fn begin(from: &str, address: &str) -> MoveBegin {
        MoveBegin {
            from: from.to_owned(),
            address: address.to_owned(),
            claim: Token(Secret::new("the-claim".to_owned())),
        }
    }

    #[test]
    fn begin_refuses_this_instance_itself_and_a_wrong_address() {
        let own = "https://new.example.com";
        assert!(addresses_fit(&begin("https://old.example.com", own), own));
        assert!(!addresses_fit(&begin(own, "https://old.example.com"), own));
        let shared = "https://someone.wix.com";
        assert!(!addresses_fit(
            &begin(shared, "https://new.example.com"),
            shared
        ));
        assert!(!addresses_fit(&begin("http://old.example.com", own), own));
    }
}
