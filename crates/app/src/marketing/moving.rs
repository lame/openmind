//! A/B tests whose shares move to the better version, once a day.

use openmind_core::experiment::{Chance, ExperimentState, Verdict, moved_shares};
use openmind_core::split::Bps;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::experiments::ExperimentRow;

use super::experiments::judged;
use crate::action::Ask;

/// Nothing moves before the counts say something. A clear winner gets all but the least shares, and
/// a person picks it to end the test.
pub(crate) fn move_all(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let tests = repos.experiments().list()?.into_iter();
    for test in tests.filter(|test| test.moves && test.state == ExperimentState::Running) {
        let chances = judged(&test, ask).map_or(Vec::new(), |verdict| chances(&test, verdict));
        for (version, share) in moved_shares(&chances, together(&test)) {
            repos.experiments().set_share(&version, share)?;
        }
    }
    Ok(())
}

/// Empty while there is nothing to go by.
fn chances(test: &ExperimentRow, verdict: Verdict) -> Vec<Chance> {
    let winner = match verdict {
        Verdict::Leaning { chances } => return chances,
        Verdict::Winner { chance } => chance.version,
        Verdict::TooEarly { .. } | Verdict::NoRealDifference => return Vec::new(),
    };
    let versions = test.versions.iter().map(|version| Chance {
        version: version.id.clone(),
        best: if version.id == winner {
            Bps::WHOLE
        } else {
            Bps::default()
        },
    });
    versions.collect()
}

/// The part of the visitors who are in the test.
fn together(test: &ExperimentRow) -> Bps {
    let shares = test.versions.iter().map(|version| version.share.get());
    Bps::new(shares.fold(0, u16::saturating_add)).unwrap_or(Bps::WHOLE)
}
