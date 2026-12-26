//! Posts of a channel on the studio's own website.

use openmind_core::id::{Id, SocialFeed, SocialPost};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::feeds::{FeedRepo, FeedRow};

use super::SqlRepos;
use crate::columns::{chosen, first, number, parsed, saved, word};

fn feed(row: &dyn Row) -> Result<FeedRow, DbFault> {
    Ok(FeedRow {
        id: parsed(row, "feed_id")?,
        channel: parsed(row, "channel_id")?,
        name: row.text("name")?,
        hashtag: row.maybe_text("hashtag")?,
        most: number(row, "most")?,
        layout: chosen(row, "layout")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> FeedRepo for SqlRepos<'_, S> {
    fn list(&self) -> Result<Vec<FeedRow>, DbFault> {
        self.0
            .rows("SELECT * FROM social_feeds ORDER BY feed_id", &[], feed)
    }

    fn get(&self, id: &Id<SocialFeed>) -> Result<Option<FeedRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM social_feeds WHERE feed_id = ?",
            &[id.as_str().into()],
            feed,
        )?;
        Ok(first(found))
    }

    fn add(&self, feed: &FeedRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO social_feeds (feed_id, channel_id, name, hashtag, most, layout, version)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                feed.id.as_str().into(),
                feed.channel.as_str().into(),
                feed.name.as_str().into(),
                feed.hashtag.as_deref().into(),
                i64::from(feed.most).into(),
                word(&feed.layout)?,
                i64::from(feed.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, feed: &FeedRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE social_feeds
             SET name = ?, hashtag = ?, most = ?, layout = ?, version = version + 1
             WHERE feed_id = ? AND version = ?",
            &[
                feed.name.as_str().into(),
                feed.hashtag.as_deref().into(),
                i64::from(feed.most).into(),
                word(&feed.layout)?,
                feed.id.as_str().into(),
                i64::from(feed.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn remove(&self, feed: &Id<SocialFeed>) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM social_feed_hidden WHERE feed_id = ?",
            "DELETE FROM social_feeds WHERE feed_id = ?",
        ] {
            self.0.run(sql, &[feed.as_str().into()])?;
        }
        Ok(())
    }

    fn hidden(&self, feed: &Id<SocialFeed>) -> Result<Vec<Id<SocialPost>>, DbFault> {
        self.0.rows(
            "SELECT social_post_id FROM social_feed_hidden WHERE feed_id = ?",
            &[feed.as_str().into()],
            |row| parsed(row, "social_post_id"),
        )
    }

    fn hide(&self, feed: &Id<SocialFeed>, post: &Id<SocialPost>) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO social_feed_hidden (feed_id, social_post_id) VALUES (?, ?)
             ON CONFLICT DO NOTHING",
            &[feed.as_str().into(), post.as_str().into()],
        )?;
        Ok(())
    }

    fn show_again(&self, feed: &Id<SocialFeed>, post: &Id<SocialPost>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM social_feed_hidden WHERE feed_id = ? AND social_post_id = ?",
            &[feed.as_str().into(), post.as_str().into()],
        )?;
        Ok(())
    }
}
