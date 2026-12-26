//! Channels, plans and ideas.

use jiff::Timestamp;
use jiff::civil::{Time, Weekday};
use openmind_core::id::{Channel, Id, Idea, MarketingPlan};
use openmind_core::slug::Slug;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::marketing::{ChannelRow, IdeaRow, Kept, MarketingRepo, PlanRow};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, maybe_json, maybe_parsed, maybe_time, number, parsed, saved, word,
};

const CLOCK: &str = "%H:%M";

fn channel(row: &dyn Row) -> Result<ChannelRow, DbFault> {
    Ok(ChannelRow {
        id: parsed(row, "channel_id")?,
        network: chosen(row, "network")?,
        name: row.text("name")?,
        link: row.maybe_text("link")?,
        studio: maybe_parsed(row, "studio_id")?,
        kept: match maybe_time(row, "archived_at")? {
            Some(_) => Kept::Archived,
            None => Kept::Yes,
        },
        version: number(row, "version")?,
    })
}

fn posting_time(row: &dyn Row) -> Result<(Weekday, Time), DbFault> {
    let weekday = Weekday::from_monday_zero_offset(number(row, "weekday")?);
    let weekday = weekday.map_err(|_| DbFault::Corrupt { column: "weekday" })?;
    let time = Time::strptime(CLOCK, row.text("local_time")?).map_err(|_| DbFault::Corrupt {
        column: "local_time",
    })?;
    Ok((weekday, time))
}

fn plan(row: &dyn Row) -> Result<PlanRow, DbFault> {
    Ok(PlanRow {
        id: parsed(row, "plan_id")?,
        name: row.text("name")?,
        tag: parsed(row, "tag")?,
        goal: maybe_json(row, "goal_json")?,
        first_day: parsed(row, "from_on")?,
        last_day: parsed(row, "until_on")?,
        version: number(row, "version")?,
    })
}

fn goal(plan: &PlanRow) -> Result<SqlValue, DbFault> {
    plan.goal.as_ref().map_or(Ok(SqlValue::Null), as_json)
}

fn idea(row: &dyn Row) -> Result<(IdeaRow, u32), DbFault> {
    let idea = IdeaRow {
        id: parsed(row, "idea_id")?,
        title: row.text("title")?,
        note: row.text("note")?,
        plan: maybe_parsed(row, "plan_id")?,
        author: parsed(row, "author_id")?,
        version: number(row, "version")?,
    };
    Ok((idea, number(row, "posts")?))
}

impl<S: Sql> MarketingRepo for SqlRepos<'_, S> {
    fn channels(&self) -> Result<Vec<ChannelRow>, DbFault> {
        self.0.rows(
            "SELECT channel_id, network, name, link, studio_id, archived_at, version
             FROM channels ORDER BY channel_id",
            &[],
            channel,
        )
    }

    fn add_channel(&self, channel: &ChannelRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO channels (channel_id, network, name, link, studio_id, version)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                channel.id.as_str().into(),
                word(&channel.network)?,
                channel.name.as_str().into(),
                channel.link.as_deref().into(),
                channel.studio.as_ref().map(Id::as_str).into(),
                i64::from(channel.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_channel(&self, channel: &ChannelRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE channels SET name = ?, link = ?, version = version + 1
             WHERE channel_id = ? AND version = ?",
            &[
                channel.name.as_str().into(),
                channel.link.as_deref().into(),
                channel.id.as_str().into(),
                i64::from(channel.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn archive_channel(&self, channel: &Id<Channel>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE channels SET archived_at = ? WHERE channel_id = ?",
            &[at(now), channel.as_str().into()],
        )?;
        Ok(())
    }

    fn posting_times(&self, channel: &Id<Channel>) -> Result<Vec<(Weekday, Time)>, DbFault> {
        self.0.rows(
            "SELECT weekday, local_time FROM posting_times WHERE channel_id = ?
             ORDER BY weekday, local_time",
            &[channel.as_str().into()],
            posting_time,
        )
    }

    fn set_posting_times(
        &self,
        channel: &Id<Channel>,
        times: &[(Weekday, Time)],
        version: u32,
    ) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE channels SET version = version + 1 WHERE channel_id = ? AND version = ?",
            &[channel.as_str().into(), i64::from(version).into()],
        )?;
        if changed == 0 {
            return Ok(Saved::SomeoneElseChangedIt);
        }
        self.0.run(
            "DELETE FROM posting_times WHERE channel_id = ?",
            &[channel.as_str().into()],
        )?;
        for (weekday, time) in times {
            self.0.run(
                "INSERT INTO posting_times (channel_id, weekday, local_time) VALUES (?, ?, ?)
                 ON CONFLICT DO NOTHING",
                &[
                    channel.as_str().into(),
                    i64::from(weekday.to_monday_zero_offset()).into(),
                    time.strftime(CLOCK).to_string().as_str().into(),
                ],
            )?;
        }
        Ok(Saved::Yes)
    }

    fn plans(&self) -> Result<Vec<PlanRow>, DbFault> {
        self.0.rows(
            "SELECT plan_id, name, tag, goal_json, from_on, until_on, version
             FROM marketing_plans WHERE archived_at IS NULL ORDER BY from_on, plan_id",
            &[],
            plan,
        )
    }

    fn plan_tag(&self, plan: &Id<MarketingPlan>) -> Result<Option<Slug>, DbFault> {
        let found = self.0.rows(
            "SELECT tag FROM marketing_plans WHERE plan_id = ?",
            &[plan.as_str().into()],
            |row| parsed(row, "tag"),
        )?;
        Ok(first(found))
    }

    fn plan_tags(&self) -> Result<Vec<Slug>, DbFault> {
        self.0.rows("SELECT tag FROM marketing_plans", &[], |row| {
            parsed(row, "tag")
        })
    }

    fn add_plan(&self, plan: &PlanRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO marketing_plans
               (plan_id, name, tag, goal_json, from_on, until_on, version)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                plan.id.as_str().into(),
                plan.name.as_str().into(),
                plan.tag.as_str().into(),
                goal(plan)?,
                plan.first_day.to_string().as_str().into(),
                plan.last_day.to_string().as_str().into(),
                i64::from(plan.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_plan(&self, plan: &PlanRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE marketing_plans
             SET name = ?, goal_json = ?, from_on = ?, until_on = ?, version = version + 1
             WHERE plan_id = ? AND version = ?",
            &[
                plan.name.as_str().into(),
                goal(plan)?,
                plan.first_day.to_string().as_str().into(),
                plan.last_day.to_string().as_str().into(),
                plan.id.as_str().into(),
                i64::from(plan.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn archive_plan(&self, plan: &Id<MarketingPlan>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE marketing_plans SET archived_at = ? WHERE plan_id = ?",
            &[at(now), plan.as_str().into()],
        )?;
        Ok(())
    }

    fn ideas(&self) -> Result<Vec<(IdeaRow, u32)>, DbFault> {
        self.0.rows(
            "SELECT idea_id, title, note, plan_id, author_id, version,
               (SELECT count(*) FROM social_posts AS post
                WHERE post.idea_id = ideas.idea_id AND post.state <> 'cancelled') AS posts
             FROM ideas WHERE archived_at IS NULL ORDER BY idea_id DESC",
            &[],
            idea,
        )
    }

    fn add_idea(&self, idea: &IdeaRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO ideas (idea_id, title, note, plan_id, author_id, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                idea.id.as_str().into(),
                idea.title.as_str().into(),
                idea.note.as_str().into(),
                idea.plan.as_ref().map(Id::as_str).into(),
                idea.author.as_str().into(),
                at(now),
                i64::from(idea.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_idea(&self, idea: &IdeaRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE ideas SET title = ?, note = ?, plan_id = ?, version = version + 1
             WHERE idea_id = ? AND version = ?",
            &[
                idea.title.as_str().into(),
                idea.note.as_str().into(),
                idea.plan.as_ref().map(Id::as_str).into(),
                idea.id.as_str().into(),
                i64::from(idea.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn archive_idea(&self, idea: &Id<Idea>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE ideas SET archived_at = ? WHERE idea_id = ?",
            &[at(now), idea.as_str().into()],
        )?;
        Ok(())
    }
}
