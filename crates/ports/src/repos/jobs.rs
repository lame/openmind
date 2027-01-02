//! Timed work of our own.

use jiff::Timestamp;
use openmind_core::telemetry::Plain;
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobName {
    /// Makes the sessions of each series far enough ahead.
    MakeSessions,
    /// Marks the sessions that are over.
    FinishSessions,
    /// Copies the whole database to the bucket.
    BackUp,
    /// Restores the newest backup in an empty database, to see that it works.
    TryBackup,
    /// Notes in the bucket who was erased, for a database that is lost.
    NoteErased,
    /// Ends the holds and offers that ran out, and gives the places to those who wait.
    MoveWaitlists,
    /// Settles who came, a day after the end.
    SettleVisits,
    /// Makes the sessions of standing times.
    KeepStandingTimes,
    /// Takes their visits from passes, once they can no longer be cancelled for free.
    PayStandingTimes,
    /// Ends the passes whose last day is over.
    EndPasses,
    /// Forgets which plan brought someone, after 400 days.
    ForgetArrivals,
    /// Gives clients their credit for friends who came.
    RewardFriends,
    /// Plans the emails that send themselves.
    WriteToClients,
    /// Moves the shares of A/B tests to the better version.
    MoveShares,
    /// Tells managers of classes for which nobody was found.
    SeekSubstitutes,
    /// Bills the periods of memberships, and begins and ends their freezes.
    BillMemberships,
    /// Writes what memberships earned until today.
    EarnMemberships,
    /// Deletes what people began to fill in and left. Its name is from when it deleted old answers too.
    ForgetAnswers,
    /// Plans the emails that remind clients of their visits.
    PlanReminders,
    /// Plans the emails with the numbers of the last week or month.
    PlanNumbers,
    /// Plans the emails about the board.
    PlanBoardEmails,
    /// Plans to read what moved in the balances at the provider.
    ReadBalances,
    /// Counts what the books should say in another way.
    CheckBooks,
    /// Brings a studio over from another system, piece by piece.
    BringOver,
    /// Makes the changes to flags whose time has come.
    ChangeFlags,
    /// Starts the build of websites when something changed that they show.
    WatchForSites,
    /// Looks whether a test on a flag did harm, and forgets the visitors of old ones.
    WatchFlagTests,
    /// Asks of each connected app whether it is behind.
    CompareApps,
    /// Keeps the copy for reports current.
    TendReports,
    /// Looks how the installation does, and tells its owners if nobody else would.
    WatchHealth,
}

impl JobName {
    pub const ALL: [Self; 30] = [
        Self::WatchHealth,
        Self::MakeSessions,
        Self::FinishSessions,
        Self::MoveWaitlists,
        Self::SettleVisits,
        Self::KeepStandingTimes,
        Self::PayStandingTimes,
        Self::EndPasses,
        Self::ForgetArrivals,
        Self::RewardFriends,
        Self::WriteToClients,
        Self::MoveShares,
        Self::SeekSubstitutes,
        Self::BillMemberships,
        Self::EarnMemberships,
        Self::ForgetAnswers,
        Self::PlanReminders,
        Self::PlanNumbers,
        Self::PlanBoardEmails,
        Self::ReadBalances,
        Self::CheckBooks,
        Self::ChangeFlags,
        Self::WatchForSites,
        Self::WatchFlagTests,
        Self::CompareApps,
        Self::BackUp,
        Self::TryBackup,
        Self::NoteErased,
        Self::BringOver,
        Self::TendReports,
    ];
    /// All of `INSIDE` but the one that asks the copy for reports, which can take long.
    pub fn short() -> Vec<Self> {
        let all = Self::INSIDE.into_iter();
        all.filter(|job| *job != Self::CheckBooks).collect()
    }

    /// Those that need nothing but our own database. The watch goes first, because one of the others may
    /// be what never ends.
    pub const INSIDE: [Self; 25] = [
        Self::WatchHealth,
        Self::MakeSessions,
        Self::FinishSessions,
        Self::MoveWaitlists,
        Self::SettleVisits,
        Self::KeepStandingTimes,
        Self::PayStandingTimes,
        Self::EndPasses,
        Self::ForgetArrivals,
        Self::RewardFriends,
        Self::WriteToClients,
        Self::MoveShares,
        Self::SeekSubstitutes,
        Self::BillMemberships,
        Self::EarnMemberships,
        Self::ForgetAnswers,
        Self::PlanReminders,
        Self::PlanNumbers,
        Self::PlanBoardEmails,
        Self::ReadBalances,
        Self::CheckBooks,
        Self::ChangeFlags,
        Self::WatchForSites,
        Self::WatchFlagTests,
        Self::CompareApps,
    ];
    /// It reads files, which no transaction may wait for.
    pub const IMPORTS: [Self; 1] = [Self::BringOver];
    pub const BACKUPS: [Self; 3] = [Self::NoteErased, Self::BackUp, Self::TryBackup];
    /// These go on after a restore, when everything else waits for a person. They write to no client.
    pub const GO_ON: [Self; 5] = [
        Self::NoteErased,
        Self::BackUp,
        Self::TryBackup,
        Self::WatchHealth,
        Self::TendReports,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobRow {
    pub name: JobName,
    pub faults_in_a_row: u32,
}

pub trait JobRepo {
    /// Those of these whose time has come. One that never ran is due at once.
    fn due(&self, among: &[JobName], now: Timestamp) -> Result<Vec<JobRow>, DbFault>;
    /// Makes one due at once.
    fn hurry(&self, job: JobName, now: Timestamp) -> Result<(), DbFault>;
    /// Long work begins. If it is cut short, this stands as its fault, and it is tried again then.
    fn begin(&self, job: JobName, next: Timestamp) -> Result<(), DbFault>;
    /// Whether the last try failed. One that runs now has not, unless the one before it did.
    fn is_failing(&self, job: JobName) -> Result<bool, DbFault>;
    /// How many tries in a row failed. One that runs now does not count yet.
    fn failed_tries(&self, job: JobName) -> Result<u32, DbFault>;
    fn went_well(&self, job: JobName, now: Timestamp, next: Timestamp) -> Result<(), DbFault>;
    /// Not later than this.
    fn wake(&self, job: JobName, at: Timestamp) -> Result<(), DbFault>;
    /// When the next of these is due. `None` if one of them never ran.
    fn next(&self, among: &[JobName]) -> Result<Option<Timestamp>, DbFault>;
    /// Where it has come to, as JSON of its own.
    fn cursor(&self, job: JobName) -> Result<Option<String>, DbFault>;
    fn set_cursor(&self, job: JobName, cursor: &str, now: Timestamp) -> Result<(), DbFault>;
    fn failed(&self, job: JobName, fault: &dyn Plain, next: Timestamp) -> Result<(), DbFault>;
}
