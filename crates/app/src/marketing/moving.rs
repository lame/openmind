//! A/B tests whose shares move to the better version, once a day.

use openmind_core::experiment::{ExperimentState, Verdict, moved_shares};
use openmind_core::split::Bps;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::experiments::ExperimentRow;

use super::experiments::judged;
use crate::action::Ask;

/// Nothing moves before the counts say something. Once there is a winner, a person picks it.
pub(crate) fn move_all(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let tests = repos.experiments().list()?.into_iter();
    for test in tests.filter(|test| test.moves && test.state == ExperimentState::Running) {
        if let Some(Verdict::Leaning { chances }) = judged(&test, ask) {
            for (version, share) in moved_shares(&chances, together(&test)) {
                repos.experiments().set_share(&version, share)?;
            }
        }
    }
    Ok(())
}

/// The part of the visitors who are in the test.
fn together(test: &ExperimentRow) -> Bps {
    let shares = test.versions.iter().map(|version| version.share.get());
    Bps::new(shares.fold(0, u16::saturating_add)).unwrap_or(Bps::WHOLE)
}
