//! Posts, from the first words to the moment they are out.

use jiff::SignedDuration;
use openmind_contract::marketing::{
    ApprovePost, AskApproval, CancelPost, ChangePost, CreatePosts, MarkPosted, MovePost, PostBody,
    PostInfo, PostWhen, PostsCreated, SendPostBack,
};
use openmind_contract::problem::{FieldCode, Param, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, SocialPost};
use openmind_core::posting::{
    PostState, PostStep, WeeklySlot, is_over_daily_limit, next_free_slot,
};
use openmind_core::sign_in::after;
use openmind_core::social::{Network, PostDraft, PostKind, PostProblem, check_post};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::marketing::{ChannelRow, PostRow};
use openmind_ports::repos::{DomainEvent, Repos};

use super::media::{self, check_media};
use super::{about_channel, about_post, channel, check_plan, ideas, kept, makes, reminders, zone};
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::form::Form;

/// More than any network takes. What each one takes is told as a problem of the post, so a text can
/// be saved first and cut later.
const LONGEST_TEXT: usize = 70_000;
const LONGEST_TITLE: usize = 300;
const LONGEST_NOTE: usize = 1_000;
const MOST_CHANNELS: usize = 20;
const MOST_MEDIA: usize = 20;
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// Two years. Later is a slip of the finger.
const FURTHEST: SignedDuration = SignedDuration::from_hours(24 * 731);

/// A picture cannot be removed while a post needs it, so each one is there.
fn problems(
    network: Network,
    kind: PostKind,
    body: &PostBody,
    repos: &dyn Repos,
) -> Result<Vec<PostProblem>, DbFault> {
    let rows: Result<Vec<_>, _> = body.media.iter().map(|id| repos.media().get(id)).collect();
    let rows = rows?;
    let shown: Vec<_> = rows.iter().flatten().map(media::facts).collect();
    let draft = PostDraft {
        kind,
        title: &body.title,
        text: &body.text,
        first_comment: &body.first_comment,
        media: &shown,
    };
    Ok(check_post(&draft, network.rules()))
}

pub(super) fn info(row: PostRow, network: Network, repos: &dyn Repos) -> Result<PostInfo, DbFault> {
    Ok(PostInfo {
        problems: problems(network, row.kind, &row.body, repos)?,
        post_id: row.id,
        channel_id: row.channel,
        idea_id: row.idea,
        plan_id: row.plan,
        kind: row.kind,
        body: row.body,
        state: row.state,
        publish_at: row.publish_at,
        author_id: row.author,
        approved_by: row.approved_by,
        approver_note: row.approver_note,
        published_at: row.published_at,
        link: row.link,
        version: row.version,
    })
}

fn read_body(body: &PostBody, repos: &dyn Repos) -> Result<PostBody, Stop> {
    let mut form = Form::default();
    let body = PostBody {
        title: form.maybe_text("body.title", &body.title, LONGEST_TITLE),
        text: form.lines("body.text", &body.text, LONGEST_TEXT),
        first_comment: form.lines("body.first_comment", &body.first_comment, LONGEST_TEXT),
        media: body.media.clone(),
    };
    form.check("body.media", body.media.len() <= MOST_MEDIA);
    form.finish()?;
    check_media(&body.media, repos)?;
    Ok(body)
}

/// A post as it was seen by the caller, with its channel.
struct Opened {
    row: PostRow,
    channel: ChannelRow,
}

fn open(
    id: &Id<SocialPost>,
    version: u32,
    permission: Permission,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Opened, Stop> {
    let row = repos.posts().get(id)?.ok_or(ProblemCode::NotFound)?;
    let channel = channel(&row.channel, permission, repos, ask)?;
    if row.version != version {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    Ok(Opened { row, channel })
}

impl Opened {
    fn step(&mut self, step: PostStep) -> Result<(), ProblemCode> {
        self.row.state = self
            .row
            .state
            .after(step)
            .map_err(|_| ProblemCode::WrongMoment)?;
        Ok(())
    }

    fn must_be_ready(&self, repos: &dyn Repos) -> Result<(), Stop> {
        let network = self.channel.network;
        let found = problems(network, self.row.kind, &self.row.body, repos)?;
        found
            .is_empty()
            .then_some(())
            .ok_or_else(|| ProblemCode::PostNotReady.into())
    }

    /// The time that was wished for, if the channel can still take a post then.
    fn plan(&mut self, when: PostWhen, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
        let from = after(ask.now, SignedDuration::ZERO.saturating_sub(DAY));
        let id = &self.row.channel;
        let taken = repos.posts().times_taken(id, from, &self.row.id)?;
        let at = match when {
            PostWhen::At { at } => Some(at),
            PostWhen::NextFreeTime => next_free_slot(&self.slots(repos)?, &taken, ask.now),
        };
        let at = at.filter(|at| *at > ask.now && *at < after(ask.now, FURTHEST));
        let at = at.ok_or_else(|| Refusal::fields(&[("when", FieldCode::WrongForm)]))?;
        let most = self.channel.network.rules().posts_in_24h;
        if let Some(most) = most.filter(|most| is_over_daily_limit(at, &taken, *most)) {
            let mut refusal: Refusal = ProblemCode::DailyLimit.into();
            let most = Param::Number(most.into());
            refusal.params.insert("most".to_owned(), most);
            return Err(refusal.into());
        }
        self.row.publish_at = Some(at);
        Ok(())
    }

    fn slots(&self, repos: &dyn Repos) -> Result<Vec<WeeklySlot>, Stop> {
        let zone = zone(&self.channel, repos)?;
        let times = repos.marketing().posting_times(&self.channel.id)?;
        let slots = times.into_iter().map(|(weekday, time)| WeeklySlot {
            weekday,
            time,
            zone: zone.clone(),
        });
        Ok(slots.collect())
    }

    fn save(mut self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        kept(repos.posts().change(&self.row)?)?;
        self.row.version = self.row.version.saturating_add(1);
        note(&self.row, repos, ask)?;
        reminders::plan(&self.row, repos, ask)?;
        Ok(info(self.row, self.channel.network, repos)?)
    }
}

fn note(row: &PostRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::PostChanged {
        post: row.id.clone(),
        state: row.state,
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

fn example_body() -> PostBody {
    PostBody {
        text: "Three new morning classes start in January. See you on the mat!".to_owned(),
        ..PostBody::default()
    }
}

impl Command for CreatePosts {
    type Done = PostsCreated;
    const FACTS: Facts = Facts {
        name: "create_posts",
        path: "/api/v1/marketing/posts/create",
        title: "Write a post",
        description: "Writes a draft for each of the channels. The answer says what each network would refuse. Nothing goes out before a person approves it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            channel_ids: vec![Id::example(1)],
            kind: PostKind::Text,
            body: example_body(),
            idea_id: None,
            plan_id: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about_each(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        let mut all = Vec::new();
        for id in &self.channel_ids {
            all.push(about_channel(id, repos)?);
        }
        if all.is_empty() {
            all.push(About::default());
        }
        Ok(all)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostsCreated, Stop> {
        let body = read_body(&self.body, repos)?;
        let mut form = Form::default();
        let fits = (1..=MOST_CHANNELS).contains(&self.channel_ids.len());
        form.check("channel_ids", fits);
        form.finish()?;
        check_plan(self.plan_id.as_ref(), repos)?;
        if let Some(idea) = &self.idea_id {
            ideas::idea(idea, repos)?;
        }
        let mut items = Vec::new();
        for id in &self.channel_ids {
            let channel = channel(id, Permission::MarketingEdit, repos, ask)?;
            let row = PostRow {
                id: ask.new_id()?,
                channel: channel.id,
                idea: self.idea_id.clone(),
                plan: self.plan_id.clone(),
                kind: self.kind,
                body: body.clone(),
                state: PostState::Draft,
                publish_at: None,
                author: ask.person()?.clone(),
                approved_by: None,
                approver_note: None,
                published_at: None,
                link: None,
                version: 1,
            };
            repos.posts().add(&row, ask.now)?;
            note(&row, repos, ask)?;
            items.push(info(row, channel.network, repos)?);
        }
        Ok(PostsCreated { items })
    }
}

impl Command for ChangePost {
    type Done = PostInfo;
    const FACTS: Facts = Facts {
        name: "change_post",
        path: "/api/v1/marketing/posts/change",
        title: "Change a post",
        description: "Replaces the words of a post that is not out yet. If they were approved before, it asks for approval again and keeps its time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            post_id: Id::example(1),
            kind: PostKind::Text,
            body: example_body(),
            plan_id: None,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_post(&self.post_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        let mut post = open(
            &self.post_id,
            self.version,
            Permission::MarketingEdit,
            repos,
            ask,
        )?;
        let body = read_body(&self.body, repos)?;
        if self.plan_id != post.row.plan {
            check_plan(self.plan_id.as_ref(), repos)?;
            post.row.plan.clone_from(&self.plan_id);
        }
        // To put a post in a plan says nothing new to anyone.
        if (self.kind, &body) != (post.row.kind, &post.row.body) {
            post.step(PostStep::Edit)?;
            post.row.kind = self.kind;
            post.row.body = body;
            post.row.approved_by = None;
        }
        post.save(repos, ask)
    }
}

impl Command for AskApproval {
    type Done = PostInfo;
    const FACTS: Facts = Facts {
        name: "ask_post_approval",
        path: "/api/v1/marketing/posts/ask-approval",
        title: "Ask for approval of a post",
        description: "Asks someone who may approve to look at a draft, for a time or for the next free one. The time is kept for it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            post_id: Id::example(1),
            when: Some(PostWhen::NextFreeTime),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_post(&self.post_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        let mut post = open(
            &self.post_id,
            self.version,
            Permission::MarketingEdit,
            repos,
            ask,
        )?;
        post.step(PostStep::AskApproval)?;
        post.must_be_ready(repos)?;
        post.row.approver_note = None;
        post.row.publish_at = None;
        if let Some(when) = self.when {
            post.plan(when, repos, ask)?;
        }
        post.save(repos, ask)
    }
}

impl Command for ApprovePost {
    type Done = PostInfo;
    const FACTS: Facts = Facts {
        name: "approve_post",
        path: "/api/v1/marketing/posts/approve",
        title: "Approve a post",
        description: "Approves the words of a post as they are, and plans it for a time, for the next free one, or for the time that was asked for.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            post_id: Id::example(1),
            when: None,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::MarketingApprove)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_post(&self.post_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        let mut post = open(
            &self.post_id,
            self.version,
            Permission::MarketingApprove,
            repos,
            ask,
        )?;
        post.step(PostStep::Approve)?;
        post.must_be_ready(repos)?;
        let asked_for = post.row.publish_at.map(|at| PostWhen::At { at });
        let when = self.when.or(asked_for);
        let when = when.ok_or_else(|| Refusal::fields(&[("when", FieldCode::Missing)]))?;
        post.plan(when, repos, ask)?;
        post.row.approved_by = Some(ask.person()?.clone());
        post.row.approver_note = None;
        post.save(repos, ask)
    }
}

impl Command for SendPostBack {
    type Done = PostInfo;
    const FACTS: Facts = Facts {
        name: "send_post_back",
        path: "/api/v1/marketing/posts/send-back",
        title: "Send a post back",
        description: "Gives a post back to its author with a note on what should change.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            post_id: Id::example(1),
            note: "Please add the price.".to_owned(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::MarketingApprove)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_post(&self.post_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        let mut post = open(
            &self.post_id,
            self.version,
            Permission::MarketingApprove,
            repos,
            ask,
        )?;
        let mut form = Form::default();
        let text = form.lines("note", &self.note, LONGEST_NOTE);
        form.must_be_there("note", &text);
        form.finish()?;
        post.step(PostStep::SendBack)?;
        post.row.approver_note = Some(text);
        post.save(repos, ask)
    }
}

impl Command for MovePost {
    type Done = PostInfo;
    const FACTS: Facts = Facts {
        name: "move_post",
        path: "/api/v1/marketing/posts/move",
        title: "Move a post",
        description: "Gives another time to a post that waits for approval or for its time. What was approved stays approved.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            post_id: Id::example(1),
            when: PostWhen::NextFreeTime,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_post(&self.post_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        let mut post = open(
            &self.post_id,
            self.version,
            Permission::MarketingEdit,
            repos,
            ask,
        )?;
        if !matches!(
            post.row.state,
            PostState::WaitingApproval | PostState::Scheduled
        ) {
            return Err(ProblemCode::WrongMoment.into());
        }
        post.plan(self.when, repos, ask)?;
        post.save(repos, ask)
    }
}

impl Command for CancelPost {
    type Done = PostInfo;
    const FACTS: Facts = Facts {
        name: "cancel_post",
        path: "/api/v1/marketing/posts/cancel",
        title: "Cancel a post",
        description: "Takes a post that is not out yet off the calendar. A change of its words makes it a draft again.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            post_id: Id::example(1),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_post(&self.post_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        let mut post = open(
            &self.post_id,
            self.version,
            Permission::MarketingEdit,
            repos,
            ask,
        )?;
        post.step(PostStep::Cancel)?;
        post.save(repos, ask)
    }
}

impl Command for MarkPosted {
    type Done = PostInfo;
    const FACTS: Facts = Facts {
        name: "mark_posted",
        path: "/api/v1/marketing/posts/mark-posted",
        title: "Say that a post is out",
        description: "Notes that a person has posted an approved post by hand, and where it stands.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            post_id: Id::example(1),
            link: Some("https://www.instagram.com/p/example".to_owned()),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_post(&self.post_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PostInfo, Stop> {
        let mut post = open(
            &self.post_id,
            self.version,
            Permission::MarketingEdit,
            repos,
            ask,
        )?;
        let mut form = Form::default();
        let link = form.web_address("link", self.link.as_deref());
        form.finish()?;
        post.step(PostStep::PostedByHand)?;
        post.row.published_at = Some(ask.now);
        post.row.link = link;
        post.save(repos, ask)
    }
}
