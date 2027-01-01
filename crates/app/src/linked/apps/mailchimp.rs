//! The people who agreed to news, in the list that the studio has at Mailchimp.
//!
//! Only who said yes goes there, with their name and language. A no goes both ways: who leaves the
//! list there has left here too, and who says no here leaves the list. A yes that is only there is
//! left where it is.

use std::collections::{BTreeMap, BTreeSet};
use std::slice;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use openmind_core::access::{Actor, OwnWork};
use openmind_core::consent::{Agreed, Consent, ConsentState, newest};
use openmind_core::id::{Connection, Id, Person};
use openmind_core::keys::hex;
use openmind_core::linked::{LinkedApp, MemberState};
use openmind_core::locale::Locale;
use openmind_core::merchant::MerchantState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::linked::{Member, MemberPage, MemberQuery, OurAudience, Put, Said, Seated};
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

/// The one thing to do about an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Nothing,
    /// Mailchimp did not take it lately. It is tried again later.
    Waits,
    Put,
    /// They said no here.
    Stop,
    /// The address is no longer anyone's here, or nobody knows any more whether they agreed.
    Remove,
    /// They had left already, so there is nothing to do there.
    Forget,
}

/// What we know here about one address.
#[derive(Clone, Copy)]
struct Known<'a> {
    link: Option<&'a AudienceLink>,
    /// Those of its people who gave an answer.
    people: &'a [NewsPerson],
    language: &'a Locale,
    now: Timestamp,
}

#[derive(Default)]
struct Todo {
    addresses: Vec<String>,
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

/// What counts for the address.
fn last(people: &[NewsPerson]) -> Option<&Consent> {
    newest(people.iter().filter_map(|person| person.consent.as_ref()))
}

/// Whoever of them said yes last. `None` if the last word was no.
fn member(people: &[NewsPerson], language: &Locale, is_back: bool) -> Option<Member> {
    let last = last(people)?;
    let person = people
        .iter()
        .find(|person| person.consent.as_ref() == Some(last))?;
    Some(Member {
        agreed: Agreed::read(person.person.clone(), Some(last))?,
        address: person.address.clone(),
        given_name: person.given_name.clone(),
        family_name: person.family_name.clone(),
        language: short(person.locale.as_ref().unwrap_or(language)),
        is_back,
    })
}

fn ids(people: &[NewsPerson]) -> Vec<Id<Person>> {
    people.iter().map(|person| person.person.clone()).collect()
}

#[derive(Serialize)]
struct Sent<'a>(&'a str, &'a str, &'a str, &'a [Id<Person>]);

/// Also of whom it is for, so that we always know whose no it is when they leave there.
fn hash(member: &Member, people: &[Id<Person>]) -> Result<String, DbFault> {
    let sent = Sent(
        &member.given_name,
        &member.family_name,
        &member.language,
        people,
    );
    let sent = serde_json::to_vec(&sent).map_err(|_| DbFault::TooLarge)?;
    let digest: [u8; 32] = Sha256::digest(&sent).into();
    Ok(hex(&digest))
}

fn has_left(link: Option<&AudienceLink>) -> bool {
    link.is_some_and(|link| link.state == MemberState::Left)
}

impl Known<'_> {
    fn is_refused(&self) -> bool {
        let at = self.link.and_then(|link| link.refused_at);
        at.is_some_and(|at| after(at, REFUSED_FOR) > self.now)
    }

    fn said_at(&self) -> Option<Timestamp> {
        self.link.and_then(|link| link.said_at)
    }

    fn next(&self) -> Result<Next, DbFault> {
        match last(self.people) {
            Some(last) if last.state == ConsentState::Granted => self.after_yes(last),
            Some(last) if last.state == ConsentState::Refused => Ok(self.after_no(last)),
            Some(_) | None => Ok(self.without_answer()),
        }
    }

    fn after_yes(&self, yes: &Consent) -> Result<Next, DbFault> {
        let is_back = has_left(self.link);
        // An older yes, of someone else at the same address, does not undo the no that came after.
        if is_back && self.said_at().is_some_and(|no| no > yes.at) {
            return Ok(Next::Nothing);
        }
        let Some(member) = member(self.people, self.language, is_back) else {
            return Ok(Next::Nothing);
        };
        let hash = hash(&member, &ids(self.people))?;
        let is_same = self.link.is_some_and(|link| link.content_hash == hash);
        Ok(match is_same {
            true if self.is_refused() => Next::Waits,
            true if !is_back && self.link.is_some_and(|link| link.refused_at.is_none()) => {
                Next::Nothing
            }
            true | false => Next::Put,
        })
    }

    /// Also for someone whom we never put there: they may have come to the list in another way.
    fn after_no(&self, no: &Consent) -> Next {
        let said_at = self.said_at();
        if has_left(self.link) && said_at.is_some_and(|said_at| said_at >= no.at) {
            Next::Nothing
        } else if said_at == Some(no.at) && self.is_refused() {
            Next::Waits
        } else {
            Next::Stop
        }
    }

    fn without_answer(&self) -> Next {
        match self.link {
            None => Next::Nothing,
            // We remember that they left, for the day on which they say yes again.
            Some(_) if has_left(self.link) && !self.people.is_empty() => Next::Nothing,
            Some(_) if has_left(self.link) => Next::Forget,
            Some(link) if link.said_at.is_none() && self.is_refused() => Next::Waits,
            Some(_) => Next::Remove,
        }
    }
}

/// What differs. A no goes first.
fn todo(link: &Id<Connection>, repos: &dyn Repos, now: Timestamp) -> Result<Todo, DbFault> {
    let Some(company) = repos.company().get()? else {
        return Ok(Todo::default());
    };
    let there = repos.audience_links().in_audience(link)?;
    let there: BTreeMap<_, _> = there
        .into_iter()
        .map(|link| (link.address.clone(), link))
        .collect();
    let mailboxes = mailboxes(repos)?;
    let all: BTreeSet<&String> = there.keys().chain(mailboxes.keys()).collect();
    let mut puts = Vec::new();
    let mut todo = Todo::default();
    for address in all {
        let known = Known {
            link: there.get(address),
            people: mailboxes.get(address).map_or(&[], Vec::as_slice),
            language: &company.default_locale,
            now,
        };
        match known.next()? {
            Next::Nothing => {}
            Next::Waits => todo.is_refused = true,
            Next::Put => puts.push(address.clone()),
            Next::Stop | Next::Remove | Next::Forget => todo.addresses.push(address.clone()),
        }
    }
    todo.addresses.append(&mut puts);
    Ok(todo)
}

/// Whether to hear first what people chose there.
fn must_read(read: Option<&AudienceRead>, every: SignedDuration, now: Timestamp) -> bool {
    read.is_none_or(|read| read.next.is_some() || after(read.begun, every) <= now)
}

/// Someone left the list. That is a no for all who read emails at this address, and for those whom we
/// sent there and who have another address by now. Only a later yes by their own hands counts more:
/// what staff wrote down does not, because staff could not know of it.
fn heed_no(
    (link, now): (&Id<Connection>, Timestamp),
    said: &Said,
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    let there = repos.audience_links().audience_link(link, &said.address)?;
    let at = said.at.unwrap_or(now);
    let is_known = there.as_ref().and_then(|there| there.left_at) >= Some(at);
    if is_known && has_left(there.as_ref()) {
        return Ok(());
    }
    let here = repos
        .audience_links()
        .people_at(slice::from_ref(&said.address))?;
    let mut people: BTreeMap<_, _> = here
        .into_iter()
        .map(|person| (person.person, person.consent))
        .collect();
    let sent_for = there.filter(|there| there.state == MemberState::On);
    for person in sent_for.into_iter().flat_map(|there| there.people) {
        let consent = repos.consents().marketing_email(&person)?;
        people.entry(person).or_insert(consent);
    }
    // Someone whom nobody here knows is none of our business.
    if people.is_empty() {
        return Ok(());
    }
    let last = newest(people.values().flatten()).copied();
    let said_at = match last {
        Some(last) if last.state == ConsentState::Refused => last.at,
        Some(last) if last.state == ConsentState::Granted && last.is_later_own(at) => at,
        Some(_) | None => {
            let by = Actor::Job(OwnWork::TimedJobs);
            for person in people.keys() {
                stop(person, (&by, now), repos)?;
            }
            now
        }
    };
    let left = AudienceLink {
        address: said.address.clone(),
        state: MemberState::Left,
        people: people.into_keys().collect(),
        said_at: Some(said_at),
        left_at: Some(at),
        content_hash: String::new(),
        refused_at: None,
    };
    repos.audience_links().put_in_audience(link, &left)
}

/// Someone is on the list. A yes that is only there stays there. A no of ours that came later still
/// has to go there; one that came before they joined there does not.
fn heed_yes(link: &Id<Connection>, said: &Said, repos: &dyn Repos) -> Result<(), DbFault> {
    let people = repos
        .audience_links()
        .people_at(slice::from_ref(&said.address))?;
    let no = last(&people).filter(|last| last.state == ConsentState::Refused);
    let Some(no) = no else {
        return Ok(());
    };
    let there = repos.audience_links().audience_link(link, &said.address)?;
    let joined_later = said.at.is_some_and(|at| at > no.at);
    let state = match there {
        // Only then it was surely not we who put them there.
        None if joined_later => MemberState::Left,
        Some(there) if joined_later || there.state == MemberState::On => return Ok(()),
        Some(_) | None => MemberState::On,
    };
    let settled = state == MemberState::Left;
    let there = AudienceLink {
        address: said.address.clone(),
        state,
        people: ids(&people),
        said_at: settled.then_some(no.at),
        left_at: None,
        content_hash: String::new(),
        refused_at: None,
    };
    repos.audience_links().put_in_audience(link, &there)
}

/// Writes down here what one page of the list says.
fn heed(
    by: (&Id<Connection>, Timestamp),
    (state, members): (MemberState, &[Said]),
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    for said in members {
        match state {
            MemberState::Left => heed_no(by, said, repos)?,
            MemberState::On => heed_yes(by.0, said, repos)?,
        }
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
type ChangeWith<'a> = dyn FnMut(&dyn Repos) -> Result<(), DbFault> + 'a;

fn keep(turn: &Turn<'_>, change: &Change<'_>) -> Result<(), DbFault> {
    keep_with(turn, &mut |repos| change(repos))
}

fn keep_with(turn: &Turn<'_>, change: &mut ChangeWith<'_>) -> Result<(), DbFault> {
    turn.store.change(&mut |repos| {
        change(repos)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// How much of the list to read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Much {
    All,
    WhoLeft,
}

/// Reads on until all is known, or until the time is over. Each page is kept as it comes.
async fn hear(
    turn: &Turn<'_>,
    list: OurAudience<'_>,
    (known, much): (Option<AudienceRead>, Much),
) -> Result<Result<bool, ServiceFault>, DbFault> {
    let id = &turn.link.id;
    let begun = turn.clock.now();
    // People move about in the list meanwhile, so a round that was left lying begins again.
    let goes_on = |known: &AudienceRead| {
        known.next.is_some() && after(known.begun, READ_EVERY) > begun && much == Much::All
    };
    let mut read = known.filter(goes_on);
    loop {
        let now = read.unwrap_or(AudienceRead {
            since: known.and_then(|known| known.since),
            begun,
            next: Some((MemberState::Left, 0)),
        });
        let Some((state, from)) = now.next else {
            return Ok(Ok(true));
        };
        if much == Much::WhoLeft && state == MemberState::On {
            return Ok(Ok(true));
        }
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

/// A step that has just begun.
struct Begun {
    next: Next,
    /// Only to put someone there.
    member: Option<Member>,
    /// What we knew before.
    before: Option<AudienceLink>,
    /// What we know once it is done.
    done: AudienceLink,
}

/// Looks again at this one address right before the write, because someone may have answered since
/// the turn began. For one who goes to the list, it is written down first: if the answer gets lost,
/// we still know that it may have been we who put them there.
fn begin(turn: &Turn<'_>, address: &str) -> Result<Option<Begun>, DbFault> {
    let id = &turn.link.id;
    let mut begun = None;
    keep_with(turn, &mut |repos| {
        let Some(company) = repos.company().get()? else {
            return Ok(());
        };
        let before = repos.audience_links().audience_link(id, address)?;
        let mut people = repos.audience_links().people_at(&[address.to_owned()])?;
        people.retain(|person| person.consent.is_some());
        let known = Known {
            link: before.as_ref(),
            people: &people,
            language: &company.default_locale,
            now: turn.clock.now(),
        };
        let next = known.next()?;
        let is_back = has_left(before.as_ref());
        let member = member(&people, known.language, is_back).filter(|_| next == Next::Put);
        let ids = ids(&people);
        let content_hash = match &member {
            Some(member) => hash(member, &ids)?,
            None => String::new(),
        };
        let done = AudienceLink {
            address: address.to_owned(),
            state: match next {
                Next::Put => MemberState::On,
                Next::Nothing | Next::Waits | Next::Stop | Next::Remove | Next::Forget => {
                    MemberState::Left
                }
            },
            people: ids,
            said_at: last(&people)
                .filter(|last| last.state != ConsentState::Unknown)
                .map(|last| last.at),
            left_at: None,
            content_hash,
            refused_at: None,
        };
        if member.is_some() && !is_back {
            let content_hash = String::new();
            let maybe = AudienceLink {
                content_hash,
                ..done.clone()
            };
            repos.audience_links().put_in_audience(id, &maybe)?;
        }
        begun = Some(Begun {
            next,
            member,
            before,
            done,
        });
        Ok(())
    })?;
    Ok(begun)
}

/// Something about this one address, such as that they have to come back by themselves. It must not
/// keep the others waiting.
fn refused(begun: Begun, now: Timestamp) -> AudienceLink {
    let is_out = begun.next == Next::Put && has_left(begun.before.as_ref());
    let before = begun.before.as_ref();
    AudienceLink {
        state: if is_out {
            MemberState::Left
        } else {
            MemberState::On
        },
        // While they are out, what counts is still when they left.
        said_at: if is_out {
            before.and_then(|before| before.said_at)
        } else {
            begun.done.said_at
        },
        left_at: before.and_then(|before| before.left_at),
        refused_at: Some(now),
        ..begun.done
    }
}

/// Writes down where someone stands after they were put there. Whether the list is still there.
fn seat(turn: &Turn<'_>, begun: Begun, seated: Seated) -> Result<Put, DbFault> {
    let id = &turn.link.id;
    let now = turn.clock.now();
    let was = begun.before.as_ref().map(|before| before.state);
    let link = match (seated, was) {
        (Seated::ListGone, _) => return Ok(Put::PlaceGone),
        // They left before we knew of them, or since we last asked.
        (Seated::Left(at), None | Some(MemberState::On)) => {
            let address = begun.done.address;
            let said = Said { address, at };
            keep(turn, &|repos| {
                if crate::erasing::forget_member(repos, turn.root, (id, now, &said.address))? {
                    return Ok(());
                }
                heed_no((id, now), &said, repos)
            })?;
            return Ok(Put::Done);
        }
        // Someone new here whom the list had put away. The next step brings them back.
        (Seated::PutAway, None) => AudienceLink {
            state: MemberState::Left,
            content_hash: String::new(),
            ..begun.done
        },
        // The studio put them away there, and may have its reasons.
        (Seated::On, _) | (Seated::PutAway, Some(MemberState::On)) => begun.done,
        (Seated::NotReached, _) | (Seated::Left(_) | Seated::PutAway, Some(MemberState::Left)) => {
            refused(begun, now)
        }
    };
    keep(turn, &|repos| {
        if crate::erasing::forget_member(repos, turn.root, (id, now, &link.address))? {
            return Ok(());
        }
        repos.audience_links().put_in_audience(id, &link)
    })?;
    Ok(Put::Done)
}

#[cfg(test)]
pub(crate) fn seat_after_begin(
    turn: &Turn<'_>,
    address: &str,
    (between, is_lost): (impl FnOnce(), bool),
) -> Result<Put, DbFault> {
    let Some(begun) = begin(turn, address)? else {
        return Ok(Put::Done);
    };
    between();
    if is_lost {
        forget_if_erased(turn, address)?;
        return Ok(Put::Done);
    }
    seat(turn, begun, Seated::On)
}

/// Mailchimp may have done what it did not answer, also after the errand of someone who was erased.
fn forget_if_erased(turn: &Turn<'_>, address: &str) -> Result<(), DbFault> {
    let about = (&turn.link.id, turn.clock.now(), address);
    keep(turn, &|repos| {
        crate::erasing::forget_member(repos, turn.root, about).map(|_| ())
    })
}

/// Puts someone there. For someone new to us it asks first whether they left the list long ago.
async fn add(
    turn: &Turn<'_>,
    list: OurAudience<'_>,
    (member, begun): (&Member, &Begun),
) -> Result<Seated, ServiceFault> {
    let mailchimp = turn.apps.mailchimp();
    if begun.before.is_none() {
        let found = mailchimp.find(list, &member.address).await?;
        if let Some(out @ (Seated::Left(_) | Seated::PutAway)) = found {
            return Ok(out);
        }
    }
    match mailchimp.put(list, member).await {
        Written::Done(seated) => Ok(seated),
        Written::Maybe(fault) | Written::Not(fault) => Err(fault),
    }
}

async fn take(
    address: &str,
    list: OurAudience<'_>,
    turn: &Turn<'_>,
) -> Result<Result<Put, ServiceFault>, DbFault> {
    let id = &turn.link.id;
    let mailchimp = turn.apps.mailchimp();
    let Some(mut begun) = begin(turn, address)? else {
        return Ok(Ok(Put::Done));
    };
    let went = match (begun.next, begun.member.take()) {
        (Next::Put, Some(member)) => match add(turn, list, (&member, &begun)).await {
            Ok(seated) => return Ok(Ok(seat(turn, begun, seated)?)),
            Err(fault) => Err(fault),
        },
        (Next::Stop, _) => match mailchimp.stop(list, address).await {
            Written::Done(at) => {
                begun.done.left_at = at;
                Ok(Some(begun.done.clone()))
            }
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        },
        (Next::Remove, _) => match mailchimp.remove(list, address).await {
            Written::Done(()) => Ok(None),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        },
        (Next::Forget, _) => Ok(None),
        (Next::Put | Next::Nothing | Next::Waits, _) => return Ok(Ok(Put::Done)),
    };
    let link = match went {
        Ok(link) => link,
        Err(fault) if fault.kind == FaultKind::Refused => Some(refused(begun, turn.clock.now())),
        Err(fault) => {
            forget_if_erased(turn, address)?;
            return Ok(Err(fault));
        }
    };
    let now = turn.clock.now();
    keep(turn, &|repos| match &link {
        Some(link) => {
            if crate::erasing::forget_member(repos, turn.root, (id, now, address))? {
                return Ok(());
            }
            repos.audience_links().put_in_audience(id, link)
        }
        None => repos.audience_links().out_of_audience(id, address),
    })?;
    Ok(Ok(Put::Done))
}

/// How far the steps came.
async fn walk(
    addresses: Vec<String>,
    list: OurAudience<'_>,
    turn: &Turn<'_>,
) -> Result<Result<Reached, ServiceFault>, DbFault> {
    let is_all = addresses.len() <= WRITES_AT_ONCE;
    for address in addresses.iter().take(WRITES_AT_ONCE) {
        if turn.clock.now() > turn.until {
            return Ok(Ok(Reached::Some));
        }
        match take(address, list, turn).await? {
            Ok(Put::Done) => {}
            Ok(Put::PlaceGone) => return Ok(Ok(Reached::PlaceGone)),
            Err(fault) => return Ok(Err(fault)),
        }
    }
    Ok(Ok(if is_all { Reached::All } else { Reached::Some }))
}

fn fault(step: &'static str, kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::Mailchimp,
        step: Call(step),
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

/// Whether we still read who left another account that was connected before. Nobody goes to the new
/// one until that is known here.
fn waits_for_another(link: &Id<Connection>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let mut ending = repos.linked().ending_links()?.into_iter();
    Ok(ending.any(|one| one.app == LinkedApp::Mailchimp && one.id != *link))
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
        let is_behind = !todo.addresses.is_empty() || must_read(read.as_ref(), READ_EVERY, now);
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
            found.ok_or_else(|| fault("mailchimp.find_audience", FaultKind::NotFound))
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
            live = is_live(repos)? && !waits_for_another(id, repos)?;
            known = repos.audience_links().audience_read(id)?;
            Ok(())
        })?;
        if !live {
            return Ok(Ok(Reached::All));
        }
        if must_read(known.as_ref(), FRESH, now) {
            match hear(turn, list, (known, Much::All)).await? {
                Ok(true) => {}
                Ok(false) => return Ok(Ok(Reached::Some)),
                Err(fault) if fault.kind == FaultKind::NotFound => {
                    return Ok(Ok(Reached::PlaceGone));
                }
                Err(fault) => return Ok(Err(fault)),
            }
        }
        let mut addresses = Vec::new();
        turn.store.look(&mut |repos| {
            addresses = todo(id, repos, turn.clock.now())?.addresses;
            Ok(())
        })?;
        walk(addresses, list, turn).await
    }

    /// Reads who left since the last time. Else their no would be lost, and another account that is
    /// connected next would get them.
    async fn last_words(
        &self,
        turn: &Turn<'_>,
        place: &str,
    ) -> Result<Result<(), ServiceFault>, DbFault> {
        let mut live = false;
        let mut known = None;
        turn.store.look(&mut |repos| {
            live = is_live(repos)?;
            known = repos.audience_links().audience_read(&turn.link.id)?;
            Ok(())
        })?;
        if !live {
            return Ok(Ok(()));
        }
        let list = OurAudience {
            access: turn.access,
            id: place,
        };
        let heard = hear(turn, list, (known, Much::WhoLeft)).await?;
        Ok(heard.and_then(|is_all| {
            let more = || fault("mailchimp.last_words", FaultKind::RateLimited);
            is_all.then_some(()).ok_or_else(more)
        }))
    }

    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault> {
        repos.audience_links().forget_audience(link)
    }
}
