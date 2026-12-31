//! When the time of a post comes and we cannot post there ourselves, the one who wrote it is told
//! by email, with the words ready to copy.

use jiff::{SignedDuration, Timestamp};
use openmind_core::access::{Actor, Need, OwnWork, Permission, Strength};
use openmind_core::id::{Id, Person, SocialPost};
use openmind_core::posting::{PostState, PostStep};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::marketing::{ChannelRow, PostRow};
use openmind_ports::repos::people::Mailbox;
use openmind_ports::repos::{DomainEvent, Repos, Saved};

use super::scope;
use crate::action::{Ask, Stop};
use crate::words::{self, Letter};

/// A reminder that is a day late helps no one.
const HELPS_FOR: SignedDuration = SignedDuration::from_hours(24);

/// Wishes a reminder for a post that has just got its time. An older one, for a time that no
/// longer holds, finds that out by itself.
pub(super) fn plan(row: &PostRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let (PostState::Scheduled, Some(at)) = (row.state, row.publish_at) else {
        return Ok(());
    };
    let post = &row.id;
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: format!("remind_to_post:{post}:{}", at.as_millisecond()),
        lane: format!("post:{post}"),
        effect: Effect::RemindToPost {
            post: post.clone(),
            at,
        },
        merchant: None,
        run_after: at,
        give_up_at: after(at, HELPS_FOR),
    };
    Ok(repos.effects().add(&effect, ask.now)?)
}

/// Notes that the time of the post has come. `None` if it has another time by now, or none.
pub(crate) fn come_due(
    repos: &dyn Repos,
    post: &Id<SocialPost>,
    at: Timestamp,
    now: Timestamp,
) -> Result<Option<PostRow>, DbFault> {
    let Some(mut row) = repos.posts().get(post)? else {
        return Ok(None);
    };
    if row.publish_at != Some(at) {
        return Ok(None);
    }
    // The email may be tried more than once, the step is taken once.
    if row.state == PostState::Reminded {
        return Ok(Some(row));
    }
    let Ok(state) = row.state.after(PostStep::Remind) else {
        return Ok(None);
    };
    row.state = state;
    if repos.posts().change(&row)? == Saved::SomeoneElseChangedIt {
        return Ok(None);
    }
    let event = DomainEvent::PostChanged {
        post: row.id.clone(),
        state,
    };
    let job = Actor::Job(OwnWork::RemindToPost);
    repos.events().add(&event, &job, now)?;
    Ok(Some(row))
}

/// The email for the author, or for the one who approved it if the author no longer works on this
/// channel. `None` if neither does. The calendar shows the post as due all the same.
pub(crate) fn letter(
    repos: &dyn Repos,
    post: &PostRow,
) -> Result<Option<(Mailbox, Letter)>, DbFault> {
    let mut channels = repos.marketing().channels()?.into_iter();
    let channel = channels.find(|channel| channel.id == post.channel);
    let (Some(channel), Some(company)) = (channel, repos.company().get()?) else {
        return Ok(None);
    };
    for person in std::iter::once(&post.author).chain(&post.approved_by) {
        if !works_on(repos, person, &channel)? {
            continue;
        }
        if let Some(mailbox) = repos.people().mailbox(person)? {
            let language = mailbox.language.as_ref().unwrap_or(&company.default_locale);
            let letter = words::time_to_post(language, &channel, &post.body);
            return Ok(Some((mailbox, letter)));
        }
    }
    Ok(None)
}

fn works_on(repos: &dyn Repos, person: &Id<Person>, channel: &ChannelRow) -> Result<bool, DbFault> {
    let person = Actor::Person {
        id: person.clone(),
        roles: repos.people().roles(person)?,
        held_back: Vec::new(),
        strength: Strength::Usual,
    };
    let need = Need::Can(Permission::MarketingEdit, scope(channel.studio.as_ref()));
    Ok(person.meets(&need).is_ok())
}
