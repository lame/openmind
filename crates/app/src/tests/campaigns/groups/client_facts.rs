//! What decides about the emails that send themselves. The database works it out for many people at
//! once, and a plain rule in Rust says the same about people made up at random.

use openmind_core::auto_email::{LastPass, Visits};
use openmind_ports::repos::auto_emails::{AmongClients, Near, NearClient};

use super::*;

const LATELY: i64 = 40;

impl Someone {
    fn came_anywhere(&self) -> Vec<Visit> {
        let elsewhere = self.visits.iter().filter(|visit| {
            visit.place == 3 && !visit.is_called_off && visit.is_kept() && visit.ago >= 0
        });
        let mut all = self.came(AudienceOf::Company);
        all.extend(elsewhere);
        all
    }

    /// The last one, or all at that time. Those from before the move have no hour.
    fn latest(came: &[Visit]) -> Vec<Visit> {
        let when = |visit: &Visit| (visit.ago.checked_neg().unwrap(), visit.class != 9);
        let last = came.iter().map(when).max();
        let latest = came.iter().filter(|visit| Some(when(visit)) == last);
        latest.copied().collect()
    }

    fn expected_visits(&self) -> Option<Visits> {
        let came = self.came_anywhere();
        if Self::latest(&came).iter().all(|visit| visit.place == 3) {
            return None;
        }
        // An hour after its beginning a class of today may still be checked in for a day.
        let sure = came
            .iter()
            .filter(|visit| visit.state == "attended" || visit.ago > 0);
        let first = sure.map(|visit| days_on(visit.ago.checked_neg().unwrap()));
        let days = came.iter().map(|visit| visit.ago);
        let lately = came.iter().filter(|visit| visit.ago <= LATELY).count();
        Some(Visits {
            first_on: first.min(),
            last_on: days_on(days.min()?.checked_neg().unwrap()),
            lately: u32::try_from(lately).unwrap(),
        })
    }

    fn comes_again(&self) -> bool {
        let mut all = self.visits.iter().filter(|visit| !visit.is_called_off);
        all.any(|visit| visit.ago < 0 && matches!(visit.state, "booked" | "waitlisted"))
    }

    /// The first day, the last day and the visits left of each that may be the last one. None if any
    /// has an end that nobody can know.
    fn last_passes(&self, from: Date) -> Vec<(Date, Date, Option<u32>)> {
        let mut all = Vec::new();
        for ticket in &self.tickets {
            if ticket.state == PassState::Void || ticket.left == Some(0) {
                continue;
            }
            let end = self.window(ticket).until();
            let Some(end) = end.filter(|_| ticket.state != PassState::Paused) else {
                return vec![];
            };
            let begins = match self.window(ticket) {
                Window::Fixed { from, .. } => from,
                Window::FromFirstUse { used, .. } => used.unwrap().first,
            };
            let left = ticket.left.map(|left| u32::try_from(left).unwrap());
            all.push((begins, end, left));
        }
        all.retain(|(_, end, _)| *end >= from && !self.is_member());
        let last = all.iter().map(|(_, end, _)| *end).max();
        all.retain(|(_, end, _)| Some(*end) == last);
        all
    }

    /// Any of those where they were last.
    fn last_studios(&self) -> Vec<u8> {
        let there = Self::latest(&self.came(AudienceOf::Company));
        let there: Vec<_> = there.iter().map(|visit| visit.place).collect();
        if there.is_empty() {
            let home = self.home.filter(|home| *home != 3);
            return vec![home.unwrap_or(1)];
        }
        there
    }

    fn is_like(&self, found: &NearClient, passes_from: Date) {
        let facts = &found.facts;
        assert_eq!(facts.visits, self.expected_visits(), "{self:?}");
        assert_eq!(facts.comes_again, self.comes_again(), "{self:?}");
        let studios = self.last_studios().into_iter().map(id);
        assert!(
            studios.map(Some).any(|studio| studio == found.studio),
            "{found:?} {self:?}"
        );
        let passes = self.last_passes(passes_from);
        let same = |one: &LastPass| passes.contains(&(one.begins_on, one.ends_on, one.visits_left));
        let is_same = facts.pass.as_ref().map_or(passes.is_empty(), same);
        assert!(is_same, "{found:?} {self:?}");
    }
}

fn is_between(day: Option<Date>, days: Option<(Date, Date)>) -> bool {
    let both = day.zip(days);
    both.is_some_and(|(day, (from, until))| (from..=until).contains(&day))
}

fn is_near(client: &NearClient, near: Near) -> bool {
    let visits = client.facts.visits;
    let pass = client.facts.pass.as_ref();
    let fewest = near.visits.map(u32::from);
    is_between(visits.and_then(|visits| visits.first_on), near.first)
        || is_between(visits.map(|visits| visits.last_on), near.last)
        || is_between(pass.map(|pass| pass.ends_on), near.pass_ends)
        || visits
            .zip(fewest)
            .is_some_and(|(visits, fewest)| visits.lately >= fewest)
}

/// Each alone, and all together.
fn questions() -> [Near; 5] {
    let days = |from, until| Some((days_on(from), days_on(until)));
    let first = Near {
        first: days(-25, -4),
        ..Near::default()
    };
    let last = Near {
        last: days(-30, -9),
        ..Near::default()
    };
    let pass_ends = Near {
        pass_ends: days(3, 20),
        ..Near::default()
    };
    let visits = Near {
        visits: Some(3),
        ..Near::default()
    };
    let all = Near {
        first: first.first,
        last: last.last,
        pass_ends: pass_ends.pass_ends,
        visits: visits.visits,
    };
    [first, last, pass_ends, visits, all]
}

#[test]
fn the_database_and_the_plain_rule_agree_on_each_client() {
    let mut dice = Dice(11);
    let people: Vec<_> = (0..400).map(|number| dice.someone(number)).collect();
    let office = town(&people);
    let merchant = id(1);
    let among = AmongClients {
        merchant: &merchant,
        now: office.now,
        lately_from: days_on(LATELY.checked_neg().unwrap()),
        passes_from: days_on(-5),
    };
    let looked = office.studio.store.look(&mut |repos| {
        let mut all = Vec::new();
        for one in &people {
            let person = format!("per_1{:025}", one.number).parse().unwrap();
            let found = repos.auto_emails().client(among, &person)?.unwrap();
            one.is_like(&found, among.passes_from);
            all.push(found);
        }
        for near in questions() {
            let found = repos.auto_emails().near(among, near)?;
            let wanted: Vec<_> = all.iter().filter(|one| is_near(one, near)).collect();
            assert!(wanted.len() > 5, "{near:?} proves little");
            assert_eq!(found.iter().collect::<Vec<_>>(), wanted, "{near:?}");
        }
        Ok(())
    });
    assert!(looked.is_ok());
}
