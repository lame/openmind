//! What is planned, by day and as a list.

use jiff::ToSpan;
use jiff::civil::Date;
use openmind_contract::marketing::{MarketingCalendar, PostInfo, Posts};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Idea, MarketingPlan, SocialPost};
use openmind_core::posting::PostState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::marketing::{ChannelRow, PostFilter, PostRow};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::posts::info;
use super::{makes, may, plans};
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::form::Form;

const MOST_DAYS: i32 = 100;
const MOST_POSTS: u16 = 100;

/// The posts of the channels that the caller may work on.
fn visible(rows: Vec<PostRow>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<PostInfo>, DbFault> {
    let channels: Vec<ChannelRow> = repos.marketing().channels()?;
    let shown = |row: PostRow| {
        let channel = channels.iter().find(|channel| channel.id == row.channel)?;
        may(Permission::MarketingEdit, channel, ask).then(|| info(row, channel.network, repos))
    };
    rows.into_iter().filter_map(shown).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMarketingCalendar {
    /// Such as `2027-01-01`, on the company's clock.
    pub first_day: String,
    /// Part of the answer too. At most 100 days after the first.
    pub last_day: String,
}

impl Query for GetMarketingCalendar {
    type Answer = MarketingCalendar;
    const FACTS: Facts = Facts {
        name: "marketing_calendar",
        path: "/api/v1/marketing/calendar",
        title: "The marketing calendar",
        description: "The plans and posts between two days, also posts that wait for approval with a time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            first_day: "2027-01-01".to_owned(),
            last_day: "2027-01-31".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MarketingCalendar, Stop> {
        let mut form = Form::default();
        let first = form.read::<Date>("first_day", &self.first_day);
        let last = form.read::<Date>("last_day", &self.last_day);
        if let (Ok(first), Ok(last)) = (&first, &last) {
            let days = first.until(*last).map_or(-1, |span| span.get_days());
            form.check("last_day", (0..=MOST_DAYS).contains(&days));
        }
        form.finish()?;
        let (first, last) = (first?, last?);
        let zone = repos.company().time_zone()?;
        let end = last.checked_add(1.day()).ok();
        let from = zone.start_of(first);
        let until = end.and_then(|end| zone.start_of(end));
        let (Some(from), Some(until)) = (from, until) else {
            return Err(ProblemCode::UnreadableRequest.into());
        };
        let rows = repos.posts().between(from, until)?;
        let plans = repos.marketing().plans()?.into_iter();
        let plans = plans.filter(|plan| plan.first_day <= last && plan.last_day >= first);
        Ok(MarketingCalendar {
            time_zone: zone.name().to_owned(),
            plans: plans.map(plans::info).collect(),
            posts: visible(rows, repos, ask)?,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPosts {
    /// Only posts in this state, such as `waiting_approval`.
    #[serde(default)]
    pub state: Option<PostState>,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
    #[serde(default)]
    pub idea_id: Option<Id<Idea>>,
    /// The `next` of the answer before.
    #[serde(default)]
    pub after: Option<Id<SocialPost>>,
}

impl Query for ListPosts {
    type Answer = Posts;
    const FACTS: Facts = Facts {
        name: "list_posts",
        path: "/api/v1/marketing/posts",
        title: "Posts",
        description: "The posts, the newest first, also those without a time. They can be narrowed to a state, a plan or an idea.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            state: Some(PostState::WaitingApproval),
            plan_id: None,
            idea_id: None,
            after: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Posts, Stop> {
        let rows = repos.posts().list(&PostFilter {
            state: self.state,
            plan: self.plan_id.clone(),
            idea: self.idea_id.clone(),
            after: self.after.clone(),
            at_most: MOST_POSTS,
        })?;
        let is_full = rows.len() >= usize::from(MOST_POSTS);
        let next = rows.last().filter(|_| is_full).map(|row| row.id.clone());
        Ok(Posts {
            items: visible(rows, repos, ask)?,
            next,
        })
    }
}
