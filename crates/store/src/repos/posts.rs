//! Posts for the channels.

use jiff::Timestamp;
use openmind_core::id::{Channel, Id, SocialPost};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::marketing::{PostFilter, PostRepo, PostRow};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, saved,
    time, word,
};

fn post(row: &dyn Row) -> Result<PostRow, DbFault> {
    Ok(PostRow {
        id: parsed(row, "social_post_id")?,
        channel: parsed(row, "channel_id")?,
        idea: maybe_parsed(row, "idea_id")?,
        plan: maybe_parsed(row, "plan_id")?,
        kind: chosen(row, "kind")?,
        body: json(row, "body_json")?,
        state: chosen(row, "state")?,
        publish_at: maybe_time(row, "publish_at")?,
        author: parsed(row, "author_id")?,
        approved_by: maybe_parsed(row, "approved_by")?,
        approver_note: row.maybe_text("approver_note")?,
        published_at: maybe_time(row, "published_at")?,
        link: row.maybe_text("link")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> PostRepo for SqlRepos<'_, S> {
    fn get(&self, id: &Id<SocialPost>) -> Result<Option<PostRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM social_posts WHERE social_post_id = ?",
            &[id.as_str().into()],
            post,
        )?;
        Ok(first(found))
    }

    fn list(&self, filter: &PostFilter) -> Result<Vec<PostRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM social_posts
             WHERE (?1 IS NULL OR state = ?1) AND (?2 IS NULL OR plan_id = ?2)
               AND (?3 IS NULL OR idea_id = ?3) AND (?4 IS NULL OR social_post_id < ?4)
             ORDER BY social_post_id DESC LIMIT ?5",
            &[
                filter.state.as_ref().map_or(Ok(SqlValue::Null), word)?,
                filter.plan.as_ref().map(Id::as_str).into(),
                filter.idea.as_ref().map(Id::as_str).into(),
                filter.after.as_ref().map(Id::as_str).into(),
                i64::from(filter.at_most).into(),
            ],
            post,
        )
    }

    fn between(&self, from: Timestamp, until: Timestamp) -> Result<Vec<PostRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM social_posts
             WHERE publish_at >= ? AND publish_at < ? AND state <> 'cancelled'
             ORDER BY publish_at, social_post_id",
            &[at(from), at(until)],
            post,
        )
    }

    fn published(&self, channel: &Id<Channel>, at_most: u16) -> Result<Vec<PostRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM social_posts WHERE channel_id = ? AND state = 'published'
             ORDER BY published_at DESC, social_post_id DESC LIMIT ?",
            &[channel.as_str().into(), i64::from(at_most).into()],
            post,
        )
    }

    fn times_taken(
        &self,
        channel: &Id<Channel>,
        from: Timestamp,
        but: &Id<SocialPost>,
    ) -> Result<Vec<Timestamp>, DbFault> {
        self.0.rows(
            "SELECT publish_at FROM social_posts
             WHERE channel_id = ? AND publish_at >= ? AND social_post_id <> ?
               AND state NOT IN ('draft', 'failed', 'cancelled')",
            &[channel.as_str().into(), at(from), but.as_str().into()],
            |row| time(row, "publish_at"),
        )
    }

    fn is_channel_in_use(&self, channel: &Id<Channel>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM social_posts WHERE channel_id = ?
               AND state IN ('waiting_approval', 'scheduled', 'reminded', 'publishing', 'uncertain')
             LIMIT 1",
            &[channel.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn cancel_leftovers(&self, channel: &Id<Channel>) -> Result<Vec<Id<SocialPost>>, DbFault> {
        let posts = self.0.rows(
            "SELECT social_post_id FROM social_posts
             WHERE channel_id = ? AND state IN ('draft', 'failed') ORDER BY social_post_id",
            &[channel.as_str().into()],
            |row| parsed(row, "social_post_id"),
        )?;
        self.0.run(
            "UPDATE social_posts SET state = 'cancelled', version = version + 1
             WHERE channel_id = ? AND state IN ('draft', 'failed')",
            &[channel.as_str().into()],
        )?;
        Ok(posts)
    }

    fn add(&self, post: &PostRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO social_posts
               (social_post_id, channel_id, idea_id, plan_id, kind, body_json, state, author_id,
                created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                post.id.as_str().into(),
                post.channel.as_str().into(),
                post.idea.as_ref().map(Id::as_str).into(),
                post.plan.as_ref().map(Id::as_str).into(),
                word(&post.kind)?,
                as_json(&post.body)?,
                word(&post.state)?,
                post.author.as_str().into(),
                at(now),
                i64::from(post.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, post: &PostRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE social_posts
             SET plan_id = ?, kind = ?, body_json = ?, state = ?, publish_at = ?, approved_by = ?,
               approver_note = ?, published_at = ?, link = ?, version = version + 1
             WHERE social_post_id = ? AND version = ?",
            &[
                post.plan.as_ref().map(Id::as_str).into(),
                word(&post.kind)?,
                as_json(&post.body)?,
                word(&post.state)?,
                maybe_at(post.publish_at),
                post.approved_by.as_ref().map(Id::as_str).into(),
                post.approver_note.as_deref().into(),
                maybe_at(post.published_at),
                post.link.as_deref().into(),
                post.id.as_str().into(),
                i64::from(post.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }
}
