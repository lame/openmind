//! The people who agreed to news, in the list that the studio has at Mailchimp.
//!
//! Only who said yes goes there, with their name and language. A no goes both ways: who leaves the
//! list there has left here too, and who says no here leaves the list. A yes that is only there is
//! left where it is.

use std::collections::BTreeMap;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use openmind_core::access::{Actor, OwnWork};
use openmind_core::consent::{Agreed, ConsentState, newest};
use openmind_core::id::{Connection, Id};
use openmind_core::keys::hex;
use openmind_core::linked::MemberState;
use openmind_core::locale::Locale;
use openmind_core::merchant::MerchantState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::linked::{Member, MemberPage, MemberQuery, OurAudience, Put, Said};
use openmind_ports::repos::linked::{AudienceLink, AudienceRead, LinkRow, NewsPerson};
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step as Call, Written};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{ConnectedApp, Reached, Standing, Turn};
use crate::consents::stop;

/// In one turn, so other apps get theirs.
const WRITES_AT_ONCE: usize = 30;
/// How long a no there can take until it is here.
const READ_EVERY: SignedDuration = SignedDuration::from_hours(1);
/// Before anything is sent, a no there must not be older than this and unknown here.
const FRESH: SignedDuration = SignedDuration::from_mins(1);
/// Clocks differ, so each round looks back a little further than the last one began.
const OVERLAP: SignedDuration = SignedDuration::from_mins(10);
/// What Mailchimp did not take is tried again after this, or when it changes.
const REFUSED_FOR: SignedDuration = SignedDuration::from_hours(6);

/// Version 1.
pub struct First;

/// All that is known here of the people behind one address.
type Mailboxes = BTreeMap<String, Vec<NewsPerson>>;

enum Step {
    Put {
        member: Box<Member>,
        hash: String,
    },
    /// They said no here.
    Stop(AudienceLink),
    /// The address is no longer anyone's here, or nobody knows any more whether they agreed.
    Remove(String),
    /// They had left already, so there is nothing to do there.
    Forget(String),
}

#[derive(Default)]
struct Todo {
    steps: Vec<Step>,
    /// Mailchimp did not take some of it lately.
    is_refused: bool,
}

fn mailboxes(repos: &dyn Repos) -> Result<Mailboxes, DbFault> {
    let mut all = Mailboxes::new();
    for person in repos.audience_links().news_people()? {
        all.entry(person.address.clone()).or_default().push(person);
    }
    Ok(all)
}

/// Until a company is live, its old system still looks after what people agreed to. During a pause
/// nothing is written.
fn is_live(repos: &dyn Repos) -> Result<bool, DbFault> {
    let merchants = repos.books().merchants()?;
    Ok(merchants.iter().any(|one| one.state == MerchantState::Live))
}

/// Such as `es` for `es-US`. Mailchimp knows most languages only so.
fn short(locale: &Locale) -> String {
    let text = locale.as_str();
    let short = text.split_once('-').map_or(text, |(short, _)| short);
    short.to_owned()
}

/// Whoever of them said yes last. `None` if the last word was no.
fn member(people: &[NewsPerson], language: &Locale, is_back: bool) -> Option<Member> {
    let last = newest(people.iter().map(|person| &person.consent))?;
    let person = people.iter().find(|person| person.consent == *last)?;
    Some(Member {
        agreed: Agreed::read(person.person.clone(), Some(last))?,
        address: person.address.clone(),
        given_name: person.given_name.clone(),
        family_name: person.family_name.clone(),
        language: short(person.locale.as_ref().unwrap_or(language)),
        is_back,
    })
}

#[derive(Serialize)]
struct Sent<'a>(&'a str, &'a str, &'a str);

fn hash(member: &Member) -> Result<String, DbFault> {
    let sent = Sent(&member.given_name, &member.family_name, &member.language);
    let sent = serde_json::to_vec(&sent).map_err(|_| DbFault::TooLarge)?;
    let digest: [u8; 32] = Sha256::digest(&sent).into();
    Ok(hex(&digest))
}

fn is_no(people: &[NewsPerson]) -> bool {
    let last = newest(people.iter().map(|person| &person.consent));
    last.is_some_and(|last| last.state == ConsentState::Refused)
}

/// What to do about an address that is not to be in the list.
fn out(link: AudienceLink, people: Option<&Vec<NewsPerson>>) -> Option<Step> {
    match (link.state, people) {
        (MemberState::On, Some(people)) if is_no(people) => Some(Step::Stop(link)),
        (MemberState::On, _) => Some(Step::Remove(link.address)),
        (MemberState::Left, None) => Some(Step::Forget(link.address)),
        // We remember that they left, for the day on which they say yes again.
        (MemberState::Left, Some(_)) => None,
    }
}

/// What differs. A no goes first.
fn todo(link: &Id<Connection>, repos: &dyn Repos, now: Timestamp) -> Result<Todo, DbFault> {
    let Some(company) = repos.company().get()? else {
        return Ok(Todo::default());
    };
    let there = repos.audience_links().in_audience(link)?;
    let mut there: BTreeMap<_, _> = there
        .into_iter()
        .map(|link| (link.address.clone(), link))
        .collect();
    let mailboxes = mailboxes(repos)?;
    let mut puts = Vec::new();
    let mut todo = Todo::default();
    for (address, people) in &mailboxes {
        let is_back = there
            .get(address)
            .is_some_and(|link| link.state == MemberState::Left);
        let Some(member) = member(people, &company.default_locale, is_back) else {
            continue;
        };
        let hash = hash(&member)?;
        let has = there.remove(address);
        let has = has.filter(|has| has.content_hash == hash);
        let is_tried = |at| after(at, REFUSED_FOR) > now;
        match has.map(|has| has.refused_at) {
            Some(None) if !is_back => {}
            Some(Some(at)) if is_tried(at) => todo.is_refused = true,
            Some(_) | None => puts.push(Step::Put {
                member: Box::new(member),
                hash,
            }),
        }
    }
    let outs = there.into_values();
    let outs = outs.filter_map(|link| {
        let people = mailboxes.get(&link.address);
        out(link, people)
    });
    todo.steps = outs.chain(puts).collect();
    Ok(todo)
}

/// Whether to hear first what people chose there.
fn must_read(read: Option<&AudienceRead>, every: SignedDuration, now: Timestamp) -> bool {
    read.is_none_or(|read| read.next.is_some() || after(read.begun, every) <= now)
}

/// Writes down here what one page of the list says.
fn heed(
    (link, now): (&Id<Connection>, Timestamp),
    (state, members): (MemberState, &[Said]),
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    let mailboxes = mailboxes(repos)?;
    for said in members {
        // Someone whom nobody here knows is none of our business.
        let Some(people) = mailboxes.get(&said.address) else {
            continue;
        };
        let last = newest(people.iter().map(|person| &person.consent));
        let is_newer = last.is_none_or(|last| last.at < said.at);
        let is_no = is_no(people);
        // A yes that is only there stays there. A no of ours that came later still has to go there.
        if state == MemberState::On && (!is_no || is_newer) {
            continue;
        }
        if state == MemberState::Left && !is_no && is_newer {
            let by = Actor::Job(OwnWork::TimedJobs);
            if let Some(one) = people.first() {
                stop(&one.person, (&by, now), repos)?;
            }
        }
        let link_there = AudienceLink {
            address: said.address.clone(),
            state,
            content_hash: String::new(),
            refused_at: None,
        };
        repos.audience_links().put_in_audience(link, &link_there)?;
    }
    Ok(())
}

/// Where to go on after a page. First come those who left, and then those who are on the list.
fn next(read: AudienceRead, (state, page): (MemberState, &MemberPage)) -> AudienceRead {
    let next = match (page.next, state) {
        (Some(from), state) => Some((state, from)),
        (None, MemberState::Left) => Some((MemberState::On, 0)),
        (None, MemberState::On) => None,
    };
    let since = match next {
        Some(_) => read.since,
        None => read.begun.checked_sub(OVERLAP).ok(),
    };
    AudienceRead {
        since,
        next,
        ..read
    }
}

type Change<'a> = dyn Fn(&dyn Repos) -> Result<(), DbFault> + 'a;

fn keep(turn: &Turn<'_>, change: &Change<'_>) -> Result<(), DbFault> {
    turn.store.change(&mut |repos| {
        change(repos)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// Reads on until all is known, or until the time is over. Each page is kept as it comes.
async fn hear(
    turn: &Turn<'_>,
    list: OurAudience<'_>,
    known: Option<AudienceRead>,
) -> Result<Result<bool, ServiceFault>, DbFault> {
    let id = &turn.link.id;
    let begun = turn.clock.now();
    let mut read = known.filter(|known| known.next.is_some());
    loop {
        let now = read.unwrap_or(AudienceRead {
            since: known.and_then(|known| known.since),
            begun,
            next: Some((MemberState::Left, 0)),
        });
        let Some((state, from)) = now.next else {
            return Ok(Ok(true));
        };
        if turn.clock.now() > turn.until {
            return Ok(Ok(false));
        }
        let query = MemberQuery {
            state,
            since: now.since,
            from,
        };
        let page = match turn.apps.mailchimp().read(list, query).await {
            Ok(page) => page,
            Err(fault) => return Ok(Err(fault)),
        };
        let then = next(now, (state, &page));
        let at = turn.clock.now();
        keep(turn, &|repos| {
            heed((id, at), (state, &page.members), repos)?;
            repos.audience_links().keep_audience_read(id, &then)
        })?;
        read = Some(then);
    }
}

/// Whether the list is still there.
async fn put(
    (member, hash): (&Member, String),
    list: OurAudience<'_>,
    turn: &Turn<'_>,
) -> Result<Result<Put, ServiceFault>, DbFault> {
    let refused_at = match turn.apps.mailchimp().put(list, member).await {
        Written::Done(Put::Done) => None,
        Written::Done(Put::PlaceGone) => return Ok(Ok(Put::PlaceGone)),
        // Something about this one address, such as that they have to come back by themselves.
        Written::Not(fault) if fault.status == Some(400) => Some(turn.clock.now()),
        Written::Maybe(fault) | Written::Not(fault) => return Ok(Err(fault)),
    };
    let is_still_out = member.is_back && refused_at.is_some();
    let link = AudienceLink {
        address: member.address.clone(),
        state: if is_still_out {
            MemberState::Left
        } else {
            MemberState::On
        },
        content_hash: hash,
        refused_at,
    };
    keep(turn, &|repos| {
        repos.audience_links().put_in_audience(&turn.link.id, &link)
    })?;
    Ok(Ok(Put::Done))
}

async fn take(
    step: Step,
    list: OurAudience<'_>,
    turn: &Turn<'_>,
) -> Result<Result<Put, ServiceFault>, DbFault> {
    let id = &turn.link.id;
    let mailchimp = turn.apps.mailchimp();
    let (address, left, went) = match step {
        Step::Put { member, hash } => return put((&member, hash), list, turn).await,
        Step::Stop(link) => {
            let went = mailchimp.stop(list, &link.address).await;
            let state = MemberState::Left;
            (
                link.address.clone(),
                Some(AudienceLink { state, ..link }),
                went,
            )
        }
        Step::Remove(address) => {
            let went = mailchimp.remove(list, &address).await;
            (address, None, went)
        }
        Step::Forget(address) => (address, None, Written::Done(())),
    };
    match went {
        Written::Done(()) => {
            keep(turn, &|repos| match &left {
                Some(left) => repos.audience_links().put_in_audience(id, left),
                None => repos.audience_links().out_of_audience(id, &address),
            })?;
            Ok(Ok(Put::Done))
        }
        Written::Maybe(fault) | Written::Not(fault) => Ok(Err(fault)),
    }
}

/// How far the steps came.
async fn walk(
    steps: Vec<Step>,
    list: OurAudience<'_>,
    turn: &Turn<'_>,
) -> Result<Result<Reached, ServiceFault>, DbFault> {
    let is_all = steps.len() <= WRITES_AT_ONCE;
    for step in steps.into_iter().take(WRITES_AT_ONCE) {
        if turn.clock.now() > turn.until {
            return Ok(Ok(Reached::Some));
        }
        match take(step, list, turn).await? {
            Ok(Put::Done) => {}
            Ok(Put::PlaceGone) => return Ok(Ok(Reached::PlaceGone)),
            Err(fault) => return Ok(Err(fault)),
        }
    }
    Ok(Ok(if is_all { Reached::All } else { Reached::Some }))
}

#[async_trait(?Send)]
impl ConnectedApp for First {
    fn standing(
        &self,
        link: &LinkRow,
        repos: &dyn Repos,
        now: Timestamp,
    ) -> Result<Standing, DbFault> {
        if link.place.is_none() {
            return Ok(Standing::Behind);
        }
        if !is_live(repos)? {
            return Ok(Standing::Level);
        }
        let read = repos.audience_links().audience_read(&link.id)?;
        let todo = todo(&link.id, repos, now)?;
        let is_behind = !todo.steps.is_empty() || must_read(read.as_ref(), READ_EVERY, now);
        Ok(match (is_behind, todo.is_refused) {
            (true, _) => Standing::Behind,
            (false, true) => Standing::LevelButRefused,
            (false, false) => Standing::Level,
        })
    }

    /// There is no earlier version.
    fn take_over(&self, _: &LinkRow, _: &dyn Repos) -> Result<(), DbFault> {
        Ok(())
    }

    /// Mailchimp gives each account a list, and most plans only one. So we use the first.
    async fn make_place(&self, turn: &Turn<'_>) -> Result<Result<String, ServiceFault>, DbFault> {
        let found = turn.apps.mailchimp().first(turn.access).await;
        Ok(found.and_then(|found| {
            found.ok_or(ServiceFault {
                service: Service::Mailchimp,
                step: Call("mailchimp.find_audience"),
                kind: FaultKind::NotFound,
                status: None,
                code: None,
                retry_after: None,
            })
        }))
    }

    async fn catch_up(
        &self,
        turn: &Turn<'_>,
        place: &str,
    ) -> Result<Result<Reached, ServiceFault>, DbFault> {
        let id = &turn.link.id;
        let list = OurAudience {
            access: turn.access,
            id: place,
        };
        let now = turn.clock.now();
        let mut live = false;
        let mut known = None;
        turn.store.look(&mut |repos| {
            live = is_live(repos)?;
            known = repos.audience_links().audience_read(id)?;
            Ok(())
        })?;
        if !live {
            return Ok(Ok(Reached::All));
        }
        if must_read(known.as_ref(), FRESH, now) {
            match hear(turn, list, known).await? {
                Ok(true) => {}
                Ok(false) => return Ok(Ok(Reached::Some)),
                Err(fault) if fault.kind == FaultKind::NotFound => {
                    return Ok(Ok(Reached::PlaceGone));
                }
                Err(fault) => return Ok(Err(fault)),
            }
        }
        let mut steps = Vec::new();
        turn.store.look(&mut |repos| {
            steps = todo(id, repos, turn.clock.now())?.steps;
            Ok(())
        })?;
        walk(steps, list, turn).await
    }

    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault> {
        repos.audience_links().forget_audience(link)
    }
}
