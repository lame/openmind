//! The pages and profiles where the studio posts, and when.

use jiff::civil::{Time, Weekday};
use openmind_contract::marketing::{
    ArchiveChannel, ChangeChannel, ChannelCreated, ChannelInfo, Channels, CreateChannel,
    NetworkInfo, Networks, PostingDay, PostingTime, SetPostingTimes,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Channel, Id};
use openmind_core::posting::PostState;
use openmind_core::social::Network;
use openmind_ports::decide::About;
use openmind_ports::repos::marketing::{ChannelRow, Kept};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{about_channel, channel, kept, makes, may, scope, zone};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_NAME};

/// Of one channel in a week: eight a day.
const MOST_TIMES: usize = 56;

const DAYS: [(PostingDay, Weekday); 7] = [
    (PostingDay::Monday, Weekday::Monday),
    (PostingDay::Tuesday, Weekday::Tuesday),
    (PostingDay::Wednesday, Weekday::Wednesday),
    (PostingDay::Thursday, Weekday::Thursday),
    (PostingDay::Friday, Weekday::Friday),
    (PostingDay::Saturday, Weekday::Saturday),
    (PostingDay::Sunday, Weekday::Sunday),
];

fn note(channel: Id<Channel>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::ChannelChanged { channel };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListNetworks {}

impl Query for ListNetworks {
    type Answer = Networks;
    const FACTS: Facts = Facts {
        name: "list_networks",
        path: "/api/v1/marketing/networks",
        title: "What each network takes",
        description: "For each social network: the kinds of posts, how long a text may be, how many pictures or seconds of video, and how many posts in a day.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Networks, Stop> {
        let items = Network::ALL.map(|network| NetworkInfo {
            network,
            rules: network.rules(),
        });
        Ok(Networks {
            items: items.to_vec(),
        })
    }
}

fn info(row: ChannelRow, repos: &dyn Repos) -> Result<ChannelInfo, Stop> {
    let times = repos.marketing().posting_times(&row.id)?.into_iter();
    let posting_times = times.filter_map(|(weekday, time)| {
        let (day, _) = DAYS.into_iter().find(|(_, other)| *other == weekday)?;
        Some(PostingTime {
            weekday: day,
            time: time.strftime("%H:%M").to_string(),
        })
    });
    Ok(ChannelInfo {
        posting_times: posting_times.collect(),
        time_zone: zone(&row, repos)?.name().to_owned(),
        channel_id: row.id,
        network: row.network,
        name: row.name,
        link: row.link,
        studio_id: row.studio,
        version: row.version,
    })
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListChannels {}

impl Query for ListChannels {
    type Answer = Channels;
    const FACTS: Facts = Facts {
        name: "list_channels",
        path: "/api/v1/marketing/channels",
        title: "Channels",
        description: "The pages and profiles where the studio posts, with their weekly posting times.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Channels, Stop> {
        let rows = repos.marketing().channels()?.into_iter();
        let own =
            rows.filter(|row| row.kept == Kept::Yes && may(Permission::MarketingEdit, row, ask));
        let items: Result<_, Stop> = own.map(|row| info(row, repos)).collect();
        Ok(Channels { items: items? })
    }
}

impl Command for CreateChannel {
    type Done = ChannelCreated;
    const FACTS: Facts = Facts {
        name: "create_channel",
        path: "/api/v1/marketing/channels/create",
        title: "Add a channel",
        description: "Adds a page or profile at a social network. Posts for it can be planned at once; a person posts them by hand until the network is connected.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            network: Network::Instagram,
            name: "Harbour Yoga".to_owned(),
            link: Some("https://www.instagram.com/example".to_owned()),
            studio_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::MarketingEdit, scope(self.studio_id.as_ref()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChannelCreated, Stop> {
        let mut form = Form::default();
        let name = form.text("name", &self.name, LONGEST_NAME);
        let link = form.web_address("link", self.link.as_deref());
        form.finish()?;
        if let Some(studio) = &self.studio_id
            && !repos.company().has_studio(studio)?
        {
            return Err(ProblemCode::NotFound.into());
        }
        let row = ChannelRow {
            id: ask.new_id()?,
            network: self.network,
            name,
            link,
            studio: self.studio_id.clone(),
            kept: Kept::Yes,
            version: 1,
        };
        repos.marketing().add_channel(&row)?;
        note(row.id.clone(), repos, ask)?;
        Ok(ChannelCreated { channel_id: row.id })
    }
}

impl Command for ChangeChannel {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_channel",
        path: "/api/v1/marketing/channels/change",
        title: "Change a channel",
        description: "Replaces the name and the link of a channel.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            channel_id: Id::example(1),
            name: "Harbour Yoga".to_owned(),
            link: None,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_channel(&self.channel_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = channel(&self.channel_id, Permission::MarketingEdit, repos, ask)?;
        let mut form = Form::default();
        let name = form.text("name", &self.name, LONGEST_NAME);
        let link = form.web_address("link", self.link.as_deref());
        form.finish()?;
        let row = ChannelRow {
            name,
            link,
            version: self.version,
            ..row
        };
        kept(repos.marketing().change_channel(&row)?)?;
        note(row.id, repos, ask)
    }
}

fn read_time(time: &PostingTime) -> Option<(Weekday, Time)> {
    let (_, weekday) = DAYS.into_iter().find(|(day, _)| *day == time.weekday)?;
    let clock = Time::strptime("%H:%M", time.time.trim()).ok()?;
    Some((weekday, clock))
}

impl Command for SetPostingTimes {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_posting_times",
        path: "/api/v1/marketing/channels/set-posting-times",
        title: "Set the weekly posting times",
        description: "Replaces all weekly times of a channel. Posts that are planned already keep their time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        let time = |weekday, time: &str| PostingTime {
            weekday,
            time: time.to_owned(),
        };
        Self {
            channel_id: Id::example(1),
            posting_times: vec![
                time(PostingDay::Tuesday, "09:30"),
                time(PostingDay::Friday, "17:00"),
            ],
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_channel(&self.channel_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = channel(&self.channel_id, Permission::MarketingEdit, repos, ask)?;
        let times: Option<Vec<_>> = self.posting_times.iter().map(read_time).collect();
        let times = times.filter(|times| times.len() <= MOST_TIMES);
        let mut form = Form::default();
        form.check("posting_times", times.is_some());
        form.finish()?;
        let times = times.unwrap_or_default();
        kept(
            repos
                .marketing()
                .set_posting_times(&row.id, &times, self.version)?,
        )?;
        note(row.id, repos, ask)
    }
}

impl Command for ArchiveChannel {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_channel",
        path: "/api/v1/marketing/channels/archive",
        title: "Remove a channel",
        description: "Removes a channel that has no posts waiting, and cancels its drafts and what did not go out. What was posted there stays in the history.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            channel_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_channel(&self.channel_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = channel(&self.channel_id, Permission::MarketingEdit, repos, ask)?;
        if repos.posts().is_channel_in_use(&row.id)? {
            return Err(ProblemCode::InUse.into());
        }
        for post in repos.posts().cancel_leftovers(&row.id)? {
            let state = PostState::Cancelled;
            let event = DomainEvent::PostChanged { post, state };
            repos.events().add(&event, ask.actor, ask.now)?;
        }
        repos.marketing().archive_channel(&row.id, ask.now)?;
        note(row.id, repos, ask)
    }
}
