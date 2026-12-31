//! Channels, posts, feeds, campaigns and the emails that send themselves.

use openmind_contract::auto_emails::{ChangeAutoEmail, CountAutoEmail, TestAutoEmail};
use openmind_contract::campaigns::{
    Audience, AudienceOf, CampaignCreated, CancelCampaign, ChangeCampaign, CountAudience,
    CreateCampaign, ScheduleCampaign, TestCampaign,
};
use openmind_contract::codes::SetPlanOfCode;
use openmind_contract::feeds::{ChangeFeed, CreateFeed, FeedCreated, HideFeedPost, RemoveFeed};
use openmind_contract::marketing::{
    ApprovePost, ArchiveChannel, AskApproval, CancelPost, ChangeChannel, ChangePost,
    ChannelCreated, CreateChannel, CreatePosts, MarkPosted, MovePost, PostsCreated, SendPostBack,
    SetPostingTimes,
};
use openmind_core::id::{Campaign, Channel, SocialFeed, SocialPost};

use super::super::booking::EVE;
use super::super::marketing::hub;
use super::super::office::{ANA, Office};
use super::super::second_factor::read;
use super::super::*;
use super::{Case, Scene, missing, staff_command, staff_query};
use crate::marketing::feeds::ListFeedPosts;

struct Things {
    studio_channel: Id<Channel>,
    company_channel: Id<Channel>,
    studio_post: Id<SocialPost>,
    company_post: Id<SocialPost>,
    studio_feed: Id<SocialFeed>,
    company_feed: Id<SocialFeed>,
    studio_campaign: Id<Campaign>,
    company_campaign: Id<Campaign>,
}

/// A channel of the studio and one of the whole company, each with a post, a feed and a campaign.
pub fn scene() -> Scene {
    let office = hub();
    office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
           ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0),
           ('per_00000000070000000000000000', 'Gus', 'Hill', 'active', 0, 0);
         INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'EUR',
           'Europe/Madrid', 'none', 'live', 1, 0);
         INSERT INTO studios SELECT 'stu_00000000020000000000000000', style,
           'mer_00000000020000000000000000', 'bay', 'Bay', time_zone, locale, policy_json, state, 0, 1
         FROM studios WHERE studio_id = 'stu_00000000010000000000000000';
         INSERT INTO discounts (discount_id, merchant_id, code, kind, value, from_at, version)
         VALUES ('dsc_00000000010000000000000000', 'mer_00000000010000000000000000', 'ONE', 'percent', 1000, 0, 1),
           ('dsc_00000000020000000000000000', 'mer_00000000020000000000000000', 'TWO', 'percent', 1000, 0, 1);",
    );
    let studio_channel = channel(&office, Some(1));
    let company_channel = channel(&office, None);
    let things = Things {
        studio_post: post(&office, &studio_channel),
        company_post: post(&office, &company_channel),
        studio_feed: feed(&office, &studio_channel),
        company_feed: feed(&office, &company_channel),
        studio_campaign: campaign(&office, AudienceOf::Studio),
        company_campaign: campaign(&office, AudienceOf::Company),
        studio_channel,
        company_channel,
    };
    let mut cases = channels(&things);
    cases.extend(posts(&things));
    cases.extend(feeds(&things));
    cases.extend(campaigns(&things));
    cases.extend(auto_emails());
    cases.extend(codes());
    Scene {
        office,
        cases,
        who: &[EVE],
    }
}

fn channel(office: &Office, studio: Option<u8>) -> Id<Channel> {
    let create = CreateChannel {
        studio_id: studio.map(id),
        ..CreateChannel::example()
    };
    read::<ChannelCreated>(office.act(ANA, &create)).channel_id
}

fn post(office: &Office, channel_id: &Id<Channel>) -> Id<SocialPost> {
    let create = CreatePosts {
        channel_ids: vec![channel_id.clone()],
        ..CreatePosts::example()
    };
    let made: PostsCreated = read(office.act(ANA, &create));
    made.items.into_iter().next().unwrap().post_id
}

fn feed(office: &Office, channel_id: &Id<Channel>) -> Id<SocialFeed> {
    let create = CreateFeed {
        channel_id: channel_id.clone(),
        ..CreateFeed::example()
    };
    read::<FeedCreated>(office.act(ANA, &create)).feed_id
}

fn campaign(office: &Office, of: AudienceOf) -> Id<Campaign> {
    let create = CreateCampaign {
        studio_id: id(1),
        audience: Audience {
            of,
            ..Audience::default()
        },
        ..CreateCampaign::example()
    };
    read::<CampaignCreated>(office.act(ANA, &create)).campaign_id
}

fn channels(things: &Things) -> Vec<Case> {
    let mut cases = Vec::new();
    for channel_id in [&things.studio_channel, &things.company_channel] {
        cases.push(staff_command(&ChangeChannel {
            channel_id: channel_id.clone(),
            ..ChangeChannel::example()
        }));
        cases.push(staff_command(&SetPostingTimes {
            channel_id: channel_id.clone(),
            ..SetPostingTimes::example()
        }));
        cases.push(staff_command(&ArchiveChannel {
            channel_id: channel_id.clone(),
        }));
    }
    cases.push(missing(staff_command(&ChangeChannel {
        channel_id: id(99),
        ..ChangeChannel::example()
    })));
    cases
}

fn posts(things: &Things) -> Vec<Case> {
    let mut cases = vec![
        staff_command(&CreatePosts {
            channel_ids: vec![things.studio_channel.clone()],
            ..CreatePosts::example()
        }),
        staff_command(&CreatePosts {
            channel_ids: vec![
                things.studio_channel.clone(),
                things.company_channel.clone(),
            ],
            ..CreatePosts::example()
        }),
    ];
    for post_id in [&things.studio_post, &things.company_post] {
        cases.push(staff_command(&ChangePost {
            post_id: post_id.clone(),
            ..ChangePost::example()
        }));
        cases.push(staff_command(&AskApproval {
            post_id: post_id.clone(),
            when: None,
            version: 1,
        }));
        cases.push(staff_command(&ApprovePost {
            post_id: post_id.clone(),
            when: None,
            version: 1,
        }));
        cases.push(staff_command(&SendPostBack {
            post_id: post_id.clone(),
            ..SendPostBack::example()
        }));
        cases.push(staff_command(&MovePost {
            post_id: post_id.clone(),
            ..MovePost::example()
        }));
        cases.push(staff_command(&CancelPost {
            post_id: post_id.clone(),
            version: 1,
        }));
        cases.push(staff_command(&MarkPosted {
            post_id: post_id.clone(),
            ..MarkPosted::example()
        }));
    }
    cases.push(missing(staff_command(&ChangePost {
        post_id: id(99),
        ..ChangePost::example()
    })));
    cases
}

fn feeds(things: &Things) -> Vec<Case> {
    let mut cases = Vec::new();
    for channel_id in [&things.studio_channel, &things.company_channel] {
        cases.push(staff_command(&CreateFeed {
            channel_id: channel_id.clone(),
            ..CreateFeed::example()
        }));
    }
    for (feed_id, post_id) in [
        (&things.studio_feed, &things.studio_post),
        (&things.company_feed, &things.company_post),
    ] {
        cases.push(staff_query(&ListFeedPosts {
            feed_id: feed_id.clone(),
        }));
        cases.push(staff_command(&ChangeFeed {
            feed_id: feed_id.clone(),
            ..ChangeFeed::example()
        }));
        cases.push(staff_command(&HideFeedPost {
            feed_id: feed_id.clone(),
            post_id: post_id.clone(),
            hidden: true,
        }));
        cases.push(staff_command(&RemoveFeed {
            feed_id: feed_id.clone(),
        }));
    }
    cases
}

fn campaigns(things: &Things) -> Vec<Case> {
    let mut cases = Vec::new();
    for campaign_id in [&things.studio_campaign, &things.company_campaign] {
        cases.push(staff_query(&CountAudience {
            campaign_id: campaign_id.clone(),
        }));
        cases.push(staff_command(&TestCampaign {
            campaign_id: campaign_id.clone(),
            language: "en".to_owned(),
        }));
        cases.push(staff_command(&CancelCampaign {
            campaign_id: campaign_id.clone(),
            version: 1,
        }));
    }
    cases.push(staff_command(&ChangeCampaign {
        campaign_id: things.studio_campaign.clone(),
        ..ChangeCampaign::example()
    }));
    cases.push(staff_command(&ChangeCampaign {
        campaign_id: things.company_campaign.clone(),
        audience: Audience {
            of: AudienceOf::Company,
            ..Audience::default()
        },
        ..ChangeCampaign::example()
    }));
    cases.push(staff_command(&ChangeCampaign {
        campaign_id: things.studio_campaign.clone(),
        audience: Audience {
            of: AudienceOf::Company,
            ..Audience::default()
        },
        ..ChangeCampaign::example()
    }));
    for campaign_id in [&things.studio_campaign, &things.company_campaign] {
        cases.push(staff_command(&ScheduleCampaign {
            campaign_id: campaign_id.clone(),
            version: 1,
            ..ScheduleCampaign::example()
        }));
    }
    for of in [AudienceOf::Studio, AudienceOf::Company] {
        cases.push(staff_command(&CreateCampaign {
            studio_id: id(1),
            audience: Audience {
                of,
                ..Audience::default()
            },
            ..CreateCampaign::example()
        }));
    }
    cases.push(missing(staff_command(&CreateCampaign {
        studio_id: id(99),
        ..CreateCampaign::example()
    })));
    cases
}

fn auto_emails() -> Vec<Case> {
    vec![
        staff_query(&CountAutoEmail::example()),
        staff_command(&ChangeAutoEmail::example()),
        staff_command(&TestAutoEmail::example()),
        missing(staff_command(&TestAutoEmail {
            studio_id: id(99),
            ..TestAutoEmail::example()
        })),
    ]
}

/// A code of who sells at studio 1, one of who sells at studio 2, and one that is not there.
fn codes() -> Vec<Case> {
    let put = |number| {
        staff_command(&SetPlanOfCode {
            discount_id: id(number),
            plan_id: None,
        })
    };
    vec![put(1), put(2), missing(put(99))]
}
