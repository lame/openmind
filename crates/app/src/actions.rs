//! The one list of everything Openmind can do. The routes, the API description, the web types and
//! the agent tools all come from it.

use openmind_contract::accounts::{
    AllowSignIn, BlockSignIn, FinishMyEmail, GetAccount, ListAccounts, MakeMyMainEmail,
    RemoveMyEmail, RemoveMyService, ResetSecondFactor, SignOutElsewhere, SignOutPerson,
    StartMyEmail,
};
use openmind_contract::agents::{
    AddProgram, AllowAgent, CreateApiKey, EndGrant, GetAccessAsked, RemoveProgram, StopAgents,
};
use openmind_contract::appointments::{
    ArchiveAppointmentOption, BookAppointment, BookAppointmentForClient, ChangeAppointmentOption,
    CreateAppointmentOption, GetBookableHours, ListFreeTimes, MoveAppointment,
    MoveAppointmentForClient, SetBookableHours, SetTimeRules,
};
use openmind_contract::arrivals::{GetPlanResult, NoteArrival};
use openmind_contract::auto_emails::{
    AnswerLetter, ChangeAutoEmail, CountAutoEmail, ListAnswers, LookAtLetter, SetLetterLanguage,
    TakeOffer, TestAutoEmail, TurnAutoEmail,
};
use openmind_contract::board::{
    ChangeProject, ChangeTask, CommentOnTask, CreateProject, CreateTask, GetBoard,
    GetMyBoardEmails, GetTask, GetWeekPlan, ListClosedTasks, MoveTask, PostponeTask,
    SetMyBoardEmails, SetUpBoard,
};
use openmind_contract::bookings::{
    BookForClient, BookSession, CancelBooking, CancelForClient, ChangeClass, ChangeClassForClient,
    CheckIn, CheckMyselfIn, FindAtDesk, ForgiveBooking, GetBookingOptions, GetBookingRules,
    GetFeeTerms, GetLateCost, GetMyArrival, GetRoster, GoLive, ListClassesToChangeTo,
    ListClientBookings, ListClientPasses, ListMyBookings, ListMyPasses, MarkNoShow,
    SetBookingRules, UndoCheckIn, UsePass,
};
use openmind_contract::books::{CloseMonth, CountCash};
use openmind_contract::campaigns::{
    CancelCampaign, ChangeCampaign, CountAudience, CreateCampaign, ScheduleCampaign, TestCampaign,
};
use openmind_contract::card_accounts::{ConnectCardAccount, DisconnectCardAccount};
use openmind_contract::card_readers::{
    CheckReader, GetCardReaders, ListDeskReaders, PayAtReader, PlaceCardReader, RemoveCardReader,
    StopReader,
};
use openmind_contract::change_sets::{
    ApplyChanges, GetChangeSet, ListChangeSets, PreviewChanges, ProposeChanges, RefuseChanges,
};
use openmind_contract::checkout::{
    CheckCheckout, GetCardForm, LeaveCheckout, ListUnusedMoney, NoteMoneyReturned, StartCheckout,
};
use openmind_contract::codes::SetPlanOfCode;
use openmind_contract::company::ChangeCompany;
use openmind_contract::consents::{
    GetPersonConsents, PauseWeMissYou, SetMyConsents, SetPersonConsents, SetWeMissYou,
    StopMarketing,
};
use openmind_contract::courses::{
    AddCourseSession, CancelCourseRun, ChangeCourseRun, CreateCourseRun, LeaveCourse,
    ListCoursePeople, ListCourseRuns, ListCourses, OpenCourseRun,
};
use openmind_contract::credit::{ChangeCredit, ListClientCredit, ListMyCredit};
use openmind_contract::desk_computers::{
    ChangeDeskComputer, EndDeskComputer, OpenDeskComputer, RegisterDeskComputer, RemoveDeskPin,
    SetDeskPin, StayAtDesk, UnlockDesk,
};
use openmind_contract::discounts::{ChangeDiscount, CreateDiscount};
use openmind_contract::erasing::{
    EraseMe, ErasePerson, ListErasures, LookAtErasure, LookAtMyErasure,
};
use openmind_contract::expenses::{AddExpense, RemoveExpense};
use openmind_contract::experiments::{
    CancelExperiment, ChangeExperiment, CreateExperiment, DecideExperiment, ForeseeExperiment,
    NoteGoalReached, NoteVersionSeen, PauseExperiment, StartExperiment,
};
use openmind_contract::exports::{ListExports, ReadAllTables, ReadExport, StartExport};
use openmind_contract::favorites::{GetMyFavorites, SetMyFavorites};
use openmind_contract::feeds::{ChangeFeed, CreateFeed, HideFeedPost, RemoveFeed};
use openmind_contract::flag_tests::{
    ChangeFlagTest, ChangeMetric, CreateFlagTest, CreateMetric, NoteFlagSeen, StartFlagTest,
    StopFlagTest, TrackFlagEvent,
};
use openmind_contract::flags::{
    ApproveFlagPlan, CancelFlagPlan, ChangeFlag, CreateFlag, CreateFlagTrigger, GetFlagHistory,
    GetSegmentKeys, ListInSegment, PlanFlagChange, RemoveFlagSegment, RemoveFlagTrigger,
    SaveFlagSegment, SetFlag, SetFlagState,
};
use openmind_contract::forms::{
    ArchiveForm, ChangeForm, CreateForm, GetClientForm, GetMyForm, ListClientForms, ListMyForms,
    NotePaperForm, PublishForm, RemoveFormScan, SetFormServices, SignForm,
};
use openmind_contract::gift_cards::{GetGiftCardCode, UseGiftCard, UseGiftCardForClient};
use openmind_contract::history::GetClientHistory;
use openmind_contract::homes::{
    AddClientPlace, AddMyPlace, GetVisitAddress, ListClientPlaces, ListMyPlaces, RemoveClientPlace,
    RemoveMyPlace, SetTravelTime,
};
use openmind_contract::imports::{
    ConnectOldSystem, CutOver, DecideImportNames, DisconnectOldSystem, EndAnswerKey,
    ExplainDifference, GetImport, GetPractice, HearOldSystem, ListImportRows, ListPastVisits,
    MakeAnswerKey, RunImport, SetImportFile, StartImport, StartImportFile,
};
use openmind_contract::instructors::{ListStaff, SetInstructor};
use openmind_contract::joining::{CompareRecords, JoinRecords, KeepApart, ListDoubles};
use openmind_contract::levels::{
    ArchiveClientLevel, CreateClientLevel, EndClientLevel, GiveClientLevel, OrderClientLevels,
    RenameClientLevel,
};
use openmind_contract::linked::{
    ConnectWithKey, DisconnectApp, FinishConnection, GetMyCalendar, SetMyWorkHours, StartConnection,
};
use openmind_contract::links::{ChangeShortLink, CreateShortLink};
use openmind_contract::marketing::{
    ApprovePost, ArchiveChannel, ArchiveIdea, ArchiveMarketingPlan, AskApproval, CancelPost,
    ChangeChannel, ChangeIdea, ChangeMarketingPlan, ChangePost, CreateChannel, CreateIdea,
    CreateMarketingPlan, CreatePosts, MarkPosted, MovePost, SendPostBack, SetPostingTimes,
};
use openmind_contract::me::{EndSession, SignOut, UpdateMe};
use openmind_contract::media::{ChangeMedia, RemoveMedia, StartClip};
use openmind_contract::memberships::{
    EndMembership, EndMyMembership, FreezeMembership, FreezeMyMembership, KeepMembership,
    KeepMyMembership, ListClientMemberships, ListMyMemberships, ListOwed, ResumeBilling,
    UnfreezeMembership, UnfreezeMyMembership, WaivePeriod,
};
use openmind_contract::moving::{EndMove, GetMove, MakeMoveTicket};
use openmind_contract::notes::{ChangeNote, ListNotes, RemoveNote, WriteNote};
use openmind_contract::online::{
    ChangeLive, ClaimLiveGift, EnterLive, InviteToMeeting, LeaveWebinar, PlanLive,
    ReportLiveTrouble, SayHostIsHere, SignUpForWebinar, StopLive,
};
use openmind_contract::openid::{AllowOpenId, GetOpenIdAsked, GetOpenIdSignOut};
use openmind_contract::outside::{
    FinishOutsideSignIn, RemoveSignInProvider, SetSignInProvider, StartOutsideSignIn,
};
use openmind_contract::passes::{
    ChangeVisits, EndPass, FreezePass, GivePass, SetPassEnd, UnfreezePass,
};
use openmind_contract::pay::{
    AddPayExtra, AgreePay, EndPayTerms, GetMyPay, GetPayStatement, HoldPay, ListPay, ListPayTerms,
    MarkPayPaid, ReleasePay, RemovePayExtra,
};
use openmind_contract::payment_box::{GoOnInBox, OpenSavedCards, PayInBox, StartSavedCard};
use openmind_contract::people::{
    AddContact, ArchivePerson, ChangePerson, CreatePerson, GetMyFamily, GetPerson, LetClientIn,
    ListPeople, MakeMainContact, RemoveContact, RemoveGuardian, RestorePerson, SetGuardian,
};
use openmind_contract::photos::{ListMyPhotos, RemoveMyPhoto, RemovePhoto};
use openmind_contract::places::{
    ArchiveLocation, ArchiveRoom, ChangeLocation, ChangeRoom, ChangeStudio, CloseStudio,
    CreateLocation, CreateRoom, CreateStudio, OpenStudio,
};
use openmind_contract::problem::Problem;
use openmind_contract::products::{
    AddTaxRate, ArchiveProduct, ChangeProduct, CreateProduct, EndPrice, EndTaxRate, SetPrice,
};
use openmind_contract::referrals::{SetReferralOffer, StartReferring};
use openmind_contract::reports::{
    GetAttendance, GetMyReportEmail, GetRetention, GetSalesReport, ListReportPeople,
    ListReportSales, SetMyReportEmail,
};
use openmind_contract::requests::{
    AcceptOffer, AnswerRequest, ListMyRequests, ListOpenRequests, RequestAppointment,
    WithdrawRequest,
};
use openmind_contract::sales::{
    DropSale, GetDeskRules, GetOrder, GetSalesDays, LetBillGo, ListClientOrders, ListMyBills,
    ListMyOrders, ListSales, ListUnfinishedSales, PaySale, RefundOrder, SetDeskRules,
    SettleDispute, StartSale,
};
use openmind_contract::saved_cards::{
    CheckMyCards, GetSaveCardForm, PayMyBill, RemoveMyCard, UseMyCard,
};
use openmind_contract::schedule::{
    CancelSession, ChangeSeries, ChangeSession, CreateSeries, CreateSession, EndSeries,
    GetOfficeSchedule, GetSchedule, GetSeriesReach, ListSeries, OpenSession,
};
use openmind_contract::services::{ArchiveService, ChangeService, CreateService};
use openmind_contract::sign_in::{
    ConfirmAuthenticator, FinishEmailSignIn, FinishPasskey, FinishPasskeySignIn, FinishSecondStep,
    PasswordSignIn, RemoveAuthenticator, RemovePasskey, RenewRecoveryCodes, SetPassword, SetUp,
    StartAuthenticator, StartConfirm, StartEmailSignIn, StartPasskey, StartPasskeySignIn,
};
use openmind_contract::site_sessions::{
    AllowSiteSignIn, EndMySiteSession, EndSiteSession, FinishSiteSignIn, GetSiteSignInAsked,
    RenewSiteSession, StartSiteSignIn,
};
use openmind_contract::sites::{
    ChangeSite, CreateSite, CreateSiteKey, EndSiteKey, RemoveSite, SetSiteBuild,
};
use openmind_contract::standing::{
    EndStandingTime, ListMyStandingTimes, ListStandingTimes, StartStandingTime,
};
use openmind_contract::substitutes::{
    AnswerSubstitute, AskForSubstitute, DecideSubstitute, GetSubstituteRules, ListSubstitutions,
    SetServiceTeachers, SetSubstituteRules, StopSubstitute,
};
use openmind_contract::tags::{ArchiveTag, ChangeTag, CreateTag, TagPerson, UntagPerson};
use openmind_contract::team::{ArchiveRole, ChangeRole, CreateRole, GiveRole, TakeRole};
use openmind_contract::telling::{GetMyReminders, SetMyReminders};
use openmind_contract::texts::{
    CheckTexts, ConnectTexts, DisconnectTexts, SetMyTexts, SetTextLimit,
};
use openmind_contract::time_card::{
    ApproveWeek, GetPayHours, GetTimeCard, GiveBackWeek, ListTimeCards, RemoveTimeLine,
    SaveTimeLine, SendWeek, SetHourLimits, SetPayPeriod,
};
use openmind_contract::upkeep::{MakeBackup, TryBackup};
use openmind_contract::variables::{
    ForgetDeployment, MakeTestKey, ReadTestVariables, RemoveTestKey, RemoveVariable, SaveVariable,
};
use openmind_contract::videos::{
    BringInVideos, ChangeVideo, CheckVideos, RemoveVideo, SetUsualAccess, StartVideo,
};
use openmind_core::access::Need;
use openmind_ports::database::DbFault;
use openmind_ports::repos::{Repos, Store};
use schemars::JsonSchema;
use serde::Serialize;

use crate::action::{Ask, Command, Facts, Query, SessionChange, Stop};
use crate::agents::{ListGrants, ListPrograms};
use crate::appointments::options::{ListAppointmentOptions, ListOfficeOptions};
use crate::backups::{CompareBackup, ListBackups};
use crate::books::GetMoneyStatement;
use crate::card_accounts::ListCardAccounts;
use crate::cash::GetCashDrawer;
use crate::checkout::in_box::ShowBox;
use crate::company::{GetCompany, GetInstance};
use crate::consents::GetMyConsents;
use crate::desk_computers::{GetDesk, ListDeskComputers};
use crate::discounts::ListDiscounts;
use crate::expenses::ListExpenses;
use crate::first_steps::GetFirstSteps;
use crate::flags::ListFlags;
use crate::flags::asking::{EvaluateFlags, TryFlags};
use crate::flags::comparing::{GetFlagTestResults, ListFlagTests};
use crate::flags::metrics::ListMetrics;
use crate::flags::plans::ListFlagPlans;
use crate::flags::rules::GetFlagRules;
use crate::flags::segments::ListFlagSegments;
use crate::flags::triggers::ListFlagTriggers;
use crate::flags::using::GetFlagUse;
use crate::flags::visitors::ListFlagTestVisitors;
use crate::forms::{ListForms, scans};
use crate::imports::files;
use crate::instructors::ListInstructors;
use crate::journal::ListJournal;
use crate::levels::ListClientLevels;
use crate::linked::ListConnections;
use crate::marketing::auto_emails::ListAutoEmails;
use crate::marketing::calendar::{GetMarketingCalendar, ListPosts};
use crate::marketing::campaigns::ListCampaigns;
use crate::marketing::channels::{ListChannels, ListNetworks};
use crate::marketing::choosing::ChooseVersion;
use crate::marketing::codes::{GetCodeResults, ListMarketingCodes};
use crate::marketing::experiments::ListExperiments;
use crate::marketing::feeds::{ListFeedPosts, ListFeeds, ShowFeed};
use crate::marketing::ideas::ListIdeas;
use crate::marketing::links::ListShortLinks;
use crate::marketing::media::{self, ListMedia};
use crate::marketing::plans::ListMarketingPlans;
use crate::marketing::referrals::{GetMyReferrals, GetReferralResults};
use crate::marketing::{clips, small};
use crate::me::{GetMe, ListSessions};
use crate::month::GetMonthReport;
use crate::older_browsers::GetBrowserUse;
use crate::online::guests::ListWebinars;
use crate::online::office::{GetLiveGuests, ListOfficeLive};
use crate::outages::GetOutages;
use crate::payouts::ListPayouts;
use crate::photos;
use crate::places::{ListPlaces, ListStudios};
use crate::prices::ListTaxRates;
use crate::products::{ListAtDesk, ListForSale, ListProducts};
use crate::run::{self, Stepped};
use crate::saved_cards::ListMyCards;
use crate::services::ListServices;
use crate::sign_in::addresses::ListMyEmails;
use crate::sign_in::on_site::{GetSiteHere, GetSiteVisitor};
use crate::sign_in::{ListPasskeys, ListSignInProviders};
use crate::site_facts::GetSiteFacts;
use crate::sites::ListSites;
use crate::started::ListStarted;
use crate::substitutes::rules::ListTeachers;
use crate::tags::ListTags;
use crate::team::{ListRoles, ListTeam};
use crate::texts::accounts::ListTextAccounts;
use crate::texts::mine::GetMyTexts;
use crate::variables::ListVariables;
use crate::videos::{ListOfficeVideos, ListVideos, WatchVideo};
use crate::watch::GetHealth;
use crate::webhooks::ListWebhooks;
use openmind_contract::first_steps::LeaveOutFirstStep;
use openmind_contract::flags::NoteFlagsShown;
use openmind_contract::older_browsers::{NoteBrowser, SetOlderClients};
use openmind_contract::snapshot::GetSnapshot;
use openmind_contract::started::{DropStarted, KeepStarted};
use openmind_contract::webhooks::{
    AddWebhook, ListEvents, RemoveWebhook, ReplaceWebhookSecret, ResumeWebhook,
};

/// Sees each action with its types.
pub trait Visit {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self);
    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self);
}

/// A new action is added to its part of the list, and nowhere else.
pub fn visit(visitor: &mut impl Visit) {
    sign_in(visitor);
    company_itself(visitor);
    desk_computers(visitor);
    websites(visitor);
    roles(visitor);
    offer(visitor);
    videos(visitor);
    online(visitor);
    people(visitor);
    accounts(visitor);
    visit_marketing(visitor);
    board(visitor);
    time_cards(visitor);
    reports(visitor);
    pay(visitor);
    schedule(visitor);
    bookings(visitor);
    sales(visitor);
    memberships(visitor);
    appointments(visitor);
    change_sets(visitor);
    agents(visitor);
    upkeep(visitor);
    imports(visitor);
    moving(visitor);
}

fn moving(visitor: &mut impl Visit) {
    visitor.command::<MakeMoveTicket>();
    visitor.query::<GetMove>();
    visitor.command::<EndMove>();
}

fn upkeep(visitor: &mut impl Visit) {
    visitor.query::<GetHealth>();
    visitor.query::<ListBackups>();
    visitor.query::<CompareBackup>();
    visitor.command::<MakeBackup>();
    visitor.command::<TryBackup>();
    visitor.query::<ListVariables>();
    visitor.command::<SaveVariable>();
    visitor.command::<RemoveVariable>();
    visitor.command::<ForgetDeployment>();
    visitor.command::<MakeTestKey>();
    visitor.command::<RemoveTestKey>();
    visitor.command::<ReadTestVariables>();
}

fn videos(visitor: &mut impl Visit) {
    visitor.query::<ListVideos>();
    visitor.query::<WatchVideo>();
    visitor.query::<ListOfficeVideos>();
    visitor.command::<StartVideo>();
    visitor.command::<CheckVideos>();
    visitor.command::<ChangeVideo>();
    visitor.command::<SetUsualAccess>();
    visitor.command::<BringInVideos>();
    visitor.command::<RemoveVideo>();
}

fn online(visitor: &mut impl Visit) {
    visitor.query::<ListWebinars>();
    visitor.command::<SignUpForWebinar>();
    visitor.command::<EnterLive>();
    visitor.command::<SayHostIsHere>();
    visitor.command::<LeaveWebinar>();
    visitor.command::<ClaimLiveGift>();
    visitor.command::<InviteToMeeting>();
    visitor.command::<ReportLiveTrouble>();
    visitor.query::<ListOfficeLive>();
    visitor.query::<GetLiveGuests>();
    visitor.command::<PlanLive>();
    visitor.command::<ChangeLive>();
    visitor.command::<StopLive>();
}

fn agents(visitor: &mut impl Visit) {
    visitor.query::<GetAccessAsked>();
    visitor.command::<AllowAgent>();
    visitor.query::<ListGrants>();
    visitor.command::<EndGrant>();
    visitor.command::<StopAgents>();
    visitor.command::<CreateApiKey>();
    visitor.query::<ListPrograms>();
    visitor.command::<AddProgram>();
    visitor.command::<RemoveProgram>();
}

fn bookings(visitor: &mut impl Visit) {
    visitor.query::<GetBookingOptions>();
    visitor.query::<GetFeeTerms>();
    visitor.query::<GetLateCost>();
    visitor.command::<BookSession>();
    visitor.command::<CancelBooking>();
    visitor.query::<ListClassesToChangeTo>();
    visitor.command::<ChangeClass>();
    visitor.query::<GetMyArrival>();
    visitor.command::<CheckMyselfIn>();
    visitor.query::<GetMyFamily>();
    visitor.query::<ListMyPhotos>();
    visitor.command::<RemoveMyPhoto>();
    visitor.command::<RemovePhoto>();
    visitor.query::<GetMyReminders>();
    visitor.command::<SetMyReminders>();
    visitor.query::<ListMyBookings>();
    visitor.query::<ListMyPasses>();
    visitor.query::<GetRoster>();
    visitor.query::<FindAtDesk>();
    visitor.command::<BookForClient>();
    visitor.command::<CancelForClient>();
    visitor.command::<ChangeClassForClient>();
    visitor.command::<CheckIn>();
    visitor.command::<UndoCheckIn>();
    visitor.command::<MarkNoShow>();
    visitor.command::<ForgiveBooking>();
    visitor.command::<UsePass>();
    visitor.query::<ListClientBookings>();
    visitor.query::<ListClientPasses>();
    visitor.command::<GivePass>();
    visitor.command::<ChangeVisits>();
    visitor.command::<SetPassEnd>();
    visitor.command::<FreezePass>();
    visitor.command::<UnfreezePass>();
    visitor.command::<EndPass>();
}

fn sales(visitor: &mut impl Visit) {
    visitor.query::<ListMyOrders>();
    visitor.query::<ListMyCredit>();
    visitor.query::<GetMyReferrals>();
    visitor.command::<StartReferring>();
    visitor.query::<ListSales>();
    visitor.query::<GetSalesDays>();
    visitor.query::<ListUnfinishedSales>();
    visitor.query::<GetOrder>();
    visitor.query::<ListClientOrders>();
    visitor.query::<ListClientCredit>();
    visitor.query::<ListOwed>();
    visitor.query::<ListMyBills>();
    visitor.query::<ListClientMemberships>();
    visitor.query::<ListMyMemberships>();
    visitor.command::<StartSale>();
    visitor.command::<PaySale>();
    visitor.command::<StartCheckout>();
    visitor.query::<GetCardForm>();
    visitor.query::<ShowBox>();
    visitor.command::<StartSavedCard>();
    visitor.command::<OpenSavedCards>();
    visitor.command::<PayInBox>();
    visitor.command::<GoOnInBox>();
    visitor.command::<CheckCheckout>();
    visitor.command::<LeaveCheckout>();
    visitor.query::<ListMyCards>();
    visitor.query::<GetSaveCardForm>();
    visitor.command::<CheckMyCards>();
    visitor.command::<UseMyCard>();
    visitor.command::<RemoveMyCard>();
    visitor.command::<PayMyBill>();
    visitor.command::<DropSale>();
    visitor.query::<ListDeskReaders>();
    visitor.command::<PayAtReader>();
    visitor.command::<CheckReader>();
    visitor.command::<StopReader>();
    visitor.command::<RefundOrder>();
    visitor.command::<SettleDispute>();
    visitor.command::<ChangeCredit>();
    visitor.query::<GetGiftCardCode>();
    visitor.command::<UseGiftCard>();
    visitor.command::<UseGiftCardForClient>();
    visitor.query::<ListUnusedMoney>();
    visitor.command::<NoteMoneyReturned>();
}

fn memberships(visitor: &mut impl Visit) {
    visitor.command::<FreezeMembership>();
    visitor.command::<FreezeMyMembership>();
    visitor.command::<UnfreezeMembership>();
    visitor.command::<UnfreezeMyMembership>();
    visitor.command::<EndMembership>();
    visitor.command::<EndMyMembership>();
    visitor.command::<KeepMembership>();
    visitor.command::<KeepMyMembership>();
    visitor.command::<ResumeBilling>();
    visitor.command::<WaivePeriod>();
    visitor.command::<LetBillGo>();
    visitor.query::<GetBookingRules>();
    visitor.command::<SetBookingRules>();
    visitor.command::<GoLive>();
}

fn appointments(visitor: &mut impl Visit) {
    visitor.query::<ListAppointmentOptions>();
    visitor.query::<ListFreeTimes>();
    visitor.command::<BookAppointment>();
    visitor.command::<MoveAppointment>();
    visitor.command::<BookAppointmentForClient>();
    visitor.command::<MoveAppointmentForClient>();
    visitor.query::<ListOfficeOptions>();
    visitor.command::<CreateAppointmentOption>();
    visitor.command::<ChangeAppointmentOption>();
    visitor.command::<ArchiveAppointmentOption>();
    visitor.query::<GetBookableHours>();
    visitor.command::<SetBookableHours>();
    visitor.command::<SetTimeRules>();
    visitor.command::<RequestAppointment>();
    visitor.query::<ListMyRequests>();
    visitor.command::<AcceptOffer>();
    visitor.command::<WithdrawRequest>();
    visitor.query::<ListOpenRequests>();
    visitor.command::<AnswerRequest>();
    visitor.query::<ListMyStandingTimes>();
    visitor.query::<ListStandingTimes>();
    visitor.command::<StartStandingTime>();
    visitor.command::<EndStandingTime>();
    visitor.query::<ListMyPlaces>();
    visitor.command::<AddMyPlace>();
    visitor.command::<RemoveMyPlace>();
    visitor.query::<ListClientPlaces>();
    visitor.command::<AddClientPlace>();
    visitor.command::<RemoveClientPlace>();
    visitor.command::<SetTravelTime>();
    visitor.query::<GetVisitAddress>();
    visitor.query::<ListMyForms>();
    visitor.query::<GetMyForm>();
    visitor.command::<SignForm>();
    visitor.query::<ListClientForms>();
    visitor.query::<GetClientForm>();
    visitor.command::<NotePaperForm>();
    visitor.command::<RemoveFormScan>();
}

fn change_sets(visitor: &mut impl Visit) {
    visitor.command::<ProposeChanges>();
    visitor.command::<PreviewChanges>();
    visitor.query::<ListChangeSets>();
    visitor.query::<GetChangeSet>();
    visitor.command::<ApplyChanges>();
    visitor.command::<RefuseChanges>();
}

fn sign_in(visitor: &mut impl Visit) {
    visitor.query::<GetInstance>();
    visitor.query::<GetOutages>();
    visitor.command::<NoteBrowser>();
    visitor.query::<GetBrowserUse>();
    visitor.command::<SetOlderClients>();
    visitor.command::<SetUp>();
    visitor.query::<GetFirstSteps>();
    visitor.command::<LeaveOutFirstStep>();
    visitor.query::<ListStarted>();
    visitor.command::<KeepStarted>();
    visitor.command::<DropStarted>();
    visitor.command::<StartEmailSignIn>();
    visitor.command::<FinishEmailSignIn>();
    visitor.command::<PasswordSignIn>();
    visitor.command::<StartPasskeySignIn>();
    visitor.command::<FinishPasskeySignIn>();
    visitor.command::<StartOutsideSignIn>();
    visitor.command::<FinishOutsideSignIn>();
    visitor.command::<StartConfirm>();
    visitor.command::<FinishSecondStep>();
    visitor.command::<SetPassword>();
    visitor.command::<StartAuthenticator>();
    visitor.command::<ConfirmAuthenticator>();
    visitor.query::<ListPasskeys>();
    visitor.command::<StartPasskey>();
    visitor.command::<FinishPasskey>();
    visitor.command::<RemovePasskey>();
    visitor.command::<RenewRecoveryCodes>();
    visitor.command::<RemoveAuthenticator>();
    visitor.query::<GetMe>();
    visitor.command::<UpdateMe>();
    visitor.query::<GetMyFavorites>();
    visitor.command::<SetMyFavorites>();
    visitor.query::<ListSessions>();
    visitor.command::<EndSession>();
    visitor.command::<SignOutElsewhere>();
    visitor.query::<LookAtMyErasure>();
    visitor.command::<EraseMe>();
    visitor.query::<ListMyEmails>();
    visitor.command::<StartMyEmail>();
    visitor.command::<FinishMyEmail>();
    visitor.command::<MakeMyMainEmail>();
    visitor.command::<RemoveMyEmail>();
    visitor.command::<RemoveMyService>();
    visitor.command::<SignOut>();
}

/// The company, and what it is connected to.
fn company_itself(visitor: &mut impl Visit) {
    visitor.query::<GetCompany>();
    visitor.command::<ChangeCompany>();
    visitor.query::<ListSignInProviders>();
    visitor.command::<ConnectCardAccount>();
    visitor.command::<DisconnectCardAccount>();
    visitor.query::<GetCardReaders>();
    visitor.command::<PlaceCardReader>();
    visitor.command::<RemoveCardReader>();
    visitor.command::<StartConnection>();
    visitor.command::<FinishConnection>();
    visitor.command::<ConnectWithKey>();
    visitor.query::<GetMyCalendar>();
    visitor.command::<SetMyWorkHours>();
    visitor.command::<DisconnectApp>();
    visitor.command::<SetSignInProvider>();
    visitor.command::<RemoveSignInProvider>();
}

fn desk_computers(visitor: &mut impl Visit) {
    visitor.query::<GetDesk>();
    visitor.command::<UnlockDesk>();
    visitor.command::<StayAtDesk>();
    visitor.command::<SetDeskPin>();
    visitor.command::<RemoveDeskPin>();
    visitor.query::<ListDeskComputers>();
    visitor.command::<RegisterDeskComputer>();
    visitor.command::<ChangeDeskComputer>();
    visitor.command::<OpenDeskComputer>();
    visitor.command::<EndDeskComputer>();
}

fn websites(visitor: &mut impl Visit) {
    visitor.query::<ListSites>();
    visitor.command::<StartSiteSignIn>();
    visitor.command::<FinishSiteSignIn>();
    visitor.command::<RenewSiteSession>();
    visitor.query::<GetSiteVisitor>();
    visitor.command::<EndSiteSession>();
    visitor.query::<GetSiteHere>();
    visitor.query::<GetSiteFacts>();
    visitor.query::<GetSnapshot>();
    visitor.query::<GetSiteSignInAsked>();
    visitor.query::<GetOpenIdAsked>();
    visitor.command::<AllowOpenId>();
    visitor.query::<GetOpenIdSignOut>();
    visitor.command::<AllowSiteSignIn>();
    visitor.command::<EndMySiteSession>();
    visitor.command::<CreateSite>();
    visitor.command::<ChangeSite>();
    visitor.command::<RemoveSite>();
    visitor.command::<CreateSiteKey>();
    visitor.command::<EndSiteKey>();
    visitor.command::<SetSiteBuild>();
    visitor.query::<ListWebhooks>();
    visitor.query::<ListEvents>();
    visitor.command::<AddWebhook>();
    visitor.command::<ReplaceWebhookSecret>();
    visitor.command::<ResumeWebhook>();
    visitor.command::<RemoveWebhook>();
}

fn roles(visitor: &mut impl Visit) {
    visitor.query::<ListTeam>();
    visitor.query::<ListRoles>();
    visitor.command::<CreateRole>();
    visitor.command::<ChangeRole>();
    visitor.command::<ArchiveRole>();
    visitor.command::<GiveRole>();
    visitor.command::<TakeRole>();
    visitor.query::<ListClientLevels>();
    visitor.command::<CreateClientLevel>();
    visitor.command::<RenameClientLevel>();
    visitor.command::<OrderClientLevels>();
    visitor.command::<ArchiveClientLevel>();
    visitor.command::<GiveClientLevel>();
    visitor.command::<EndClientLevel>();
}

fn offer(visitor: &mut impl Visit) {
    visitor.query::<ListStudios>();
    visitor.query::<ListPlaces>();
    visitor.command::<CreateStudio>();
    visitor.command::<ChangeStudio>();
    visitor.command::<OpenStudio>();
    visitor.command::<CloseStudio>();
    visitor.command::<CreateLocation>();
    visitor.command::<ChangeLocation>();
    visitor.command::<ArchiveLocation>();
    visitor.command::<CreateRoom>();
    visitor.command::<ChangeRoom>();
    visitor.command::<ArchiveRoom>();
    visitor.query::<ListServices>();
    visitor.command::<CreateService>();
    visitor.command::<ChangeService>();
    visitor.command::<ArchiveService>();
    visitor.query::<ListForms>();
    visitor.command::<CreateForm>();
    visitor.command::<ChangeForm>();
    visitor.command::<PublishForm>();
    visitor.command::<SetFormServices>();
    visitor.command::<ArchiveForm>();
    money(visitor);
}

fn money(visitor: &mut impl Visit) {
    visitor.query::<ListForSale>();
    visitor.query::<ListAtDesk>();
    visitor.query::<ListProducts>();
    visitor.command::<CreateProduct>();
    visitor.command::<ChangeProduct>();
    visitor.command::<ArchiveProduct>();
    visitor.command::<SetPrice>();
    visitor.command::<EndPrice>();
    visitor.query::<ListDiscounts>();
    visitor.command::<CreateDiscount>();
    visitor.command::<ChangeDiscount>();
    visitor.query::<ListTaxRates>();
    visitor.command::<AddTaxRate>();
    visitor.command::<EndTaxRate>();
    visitor.query::<ListCardAccounts>();
    visitor.query::<ListConnections>();
    visitor.query::<GetMoneyStatement>();
    visitor.query::<GetMonthReport>();
    visitor.query::<ListJournal>();
    visitor.query::<ListExpenses>();
    visitor.command::<AddExpense>();
    visitor.command::<RemoveExpense>();
    visitor.command::<CloseMonth>();
    visitor.query::<ListPayouts>();
    visitor.query::<GetCashDrawer>();
    visitor.command::<CountCash>();
}

/// Who agreed to emails with news, and those emails.
fn campaigns(visitor: &mut impl Visit) {
    visitor.query::<ListTextAccounts>();
    visitor.command::<ConnectTexts>();
    visitor.command::<CheckTexts>();
    visitor.command::<SetTextLimit>();
    visitor.command::<DisconnectTexts>();
    visitor.query::<GetMyTexts>();
    visitor.command::<SetMyTexts>();
    visitor.query::<GetMyConsents>();
    visitor.command::<SetMyConsents>();
    visitor.command::<StopMarketing>();
    visitor.command::<PauseWeMissYou>();
    visitor.query::<LookAtLetter>();
    visitor.command::<AnswerLetter>();
    visitor.command::<TakeOffer>();
    visitor.command::<SetLetterLanguage>();
    visitor.query::<ListAnswers>();
    visitor.command::<SetWeMissYou>();
    visitor.query::<GetPersonConsents>();
    visitor.command::<SetPersonConsents>();
    visitor.query::<ListAutoEmails>();
    visitor.query::<CountAutoEmail>();
    visitor.query::<ListCampaigns>();
    visitor.query::<CountAudience>();
    visitor.command::<CreateCampaign>();
    visitor.command::<ChangeCampaign>();
    visitor.command::<ScheduleCampaign>();
    visitor.command::<CancelCampaign>();
    visitor.command::<TestCampaign>();
    visitor.command::<ChangeAutoEmail>();
    visitor.command::<TurnAutoEmail>();
    visitor.command::<TestAutoEmail>();
}

fn time_cards(visitor: &mut impl Visit) {
    visitor.query::<GetTimeCard>();
    visitor.query::<ListTimeCards>();
    visitor.query::<GetPayHours>();
    visitor.command::<SaveTimeLine>();
    visitor.command::<RemoveTimeLine>();
    visitor.command::<SendWeek>();
    visitor.command::<ApproveWeek>();
    visitor.command::<GiveBackWeek>();
    visitor.command::<SetHourLimits>();
    visitor.command::<SetPayPeriod>();
}

fn reports(visitor: &mut impl Visit) {
    visitor.query::<GetAttendance>();
    visitor.query::<GetRetention>();
    visitor.query::<ListReportPeople>();
    visitor.query::<GetSalesReport>();
    visitor.query::<ListReportSales>();
    visitor.query::<GetMyReportEmail>();
    visitor.command::<SetMyReportEmail>();
}

fn pay(visitor: &mut impl Visit) {
    visitor.query::<ListPay>();
    visitor.query::<GetPayStatement>();
    visitor.query::<GetMyPay>();
    visitor.query::<ListPayTerms>();
    visitor.command::<AgreePay>();
    visitor.command::<EndPayTerms>();
    visitor.command::<AddPayExtra>();
    visitor.command::<RemovePayExtra>();
    visitor.command::<HoldPay>();
    visitor.command::<ReleasePay>();
    visitor.command::<MarkPayPaid>();
}

fn board(visitor: &mut impl Visit) {
    visitor.query::<GetBoard>();
    visitor.query::<GetWeekPlan>();
    visitor.query::<GetMyBoardEmails>();
    visitor.query::<GetTask>();
    visitor.query::<ListClosedTasks>();
    visitor.command::<CreateTask>();
    visitor.command::<ChangeTask>();
    visitor.command::<MoveTask>();
    visitor.command::<PostponeTask>();
    visitor.command::<SetMyBoardEmails>();
    visitor.command::<CommentOnTask>();
    visitor.command::<CreateProject>();
    visitor.command::<ChangeProject>();
    visitor.command::<SetUpBoard>();
}

fn visit_marketing(visitor: &mut impl Visit) {
    visitor.query::<GetMarketingCalendar>();
    visitor.query::<ListNetworks>();
    visitor.query::<ListChannels>();
    visitor.command::<CreateChannel>();
    visitor.command::<ChangeChannel>();
    visitor.command::<SetPostingTimes>();
    visitor.command::<ArchiveChannel>();
    visitor.query::<ListMarketingPlans>();
    visitor.command::<CreateMarketingPlan>();
    visitor.command::<ChangeMarketingPlan>();
    visitor.command::<ArchiveMarketingPlan>();
    visitor.query::<ListIdeas>();
    visitor.command::<CreateIdea>();
    visitor.command::<ChangeIdea>();
    visitor.command::<ArchiveIdea>();
    visitor.query::<ListPosts>();
    visitor.command::<CreatePosts>();
    visitor.command::<ChangePost>();
    visitor.command::<AskApproval>();
    visitor.command::<ApprovePost>();
    visitor.command::<SendPostBack>();
    visitor.command::<MovePost>();
    visitor.command::<CancelPost>();
    visitor.command::<MarkPosted>();
    campaigns(visitor);
    visitor.query::<ListMedia>();
    visitor.command::<ChangeMedia>();
    visitor.command::<RemoveMedia>();
    visitor.command::<StartClip>();
    visitor.query::<GetPlanResult>();
    visitor.command::<NoteArrival>();
    visitor.query::<ListMarketingCodes>();
    visitor.query::<GetCodeResults>();
    visitor.command::<SetPlanOfCode>();
    visitor.query::<GetReferralResults>();
    visitor.command::<SetReferralOffer>();
    visitor.query::<ListShortLinks>();
    visitor.command::<CreateShortLink>();
    visitor.command::<ChangeShortLink>();
    visitor.query::<ListFeeds>();
    visitor.query::<ListFeedPosts>();
    visitor.command::<CreateFeed>();
    visitor.command::<ChangeFeed>();
    visitor.command::<HideFeedPost>();
    visitor.command::<RemoveFeed>();
    visitor.query::<ShowFeed>();
    visitor.query::<ListExperiments>();
    visitor.query::<ForeseeExperiment>();
    visitor.command::<CreateExperiment>();
    visitor.command::<ChangeExperiment>();
    visitor.command::<StartExperiment>();
    visitor.command::<PauseExperiment>();
    visitor.command::<DecideExperiment>();
    visitor.command::<CancelExperiment>();
    visitor.query::<ChooseVersion>();
    visitor.command::<NoteVersionSeen>();
    visitor.command::<NoteGoalReached>();
    flags(visitor);
}

fn flags(visitor: &mut impl Visit) {
    visitor.query::<ListFlags>();
    visitor.command::<CreateFlag>();
    visitor.command::<ChangeFlag>();
    visitor.command::<SetFlag>();
    visitor.command::<SetFlagState>();
    visitor.query::<GetFlagHistory>();
    visitor.query::<TryFlags>();
    visitor.query::<ListFlagSegments>();
    visitor.command::<SaveFlagSegment>();
    visitor.command::<ListInSegment>();
    visitor.query::<GetSegmentKeys>();
    visitor.command::<RemoveFlagSegment>();
    visitor.query::<EvaluateFlags>();
    visitor.query::<GetFlagRules>();
    visitor.query::<ListFlagPlans>();
    visitor.command::<PlanFlagChange>();
    visitor.command::<ApproveFlagPlan>();
    visitor.command::<CancelFlagPlan>();
    visitor.query::<ListMetrics>();
    visitor.command::<CreateMetric>();
    visitor.command::<ChangeMetric>();
    visitor.query::<ListFlagTests>();
    visitor.query::<GetFlagTestResults>();
    visitor.command::<CreateFlagTest>();
    visitor.command::<ChangeFlagTest>();
    visitor.command::<StartFlagTest>();
    visitor.command::<StopFlagTest>();
    visitor.command::<NoteFlagSeen>();
    visitor.command::<TrackFlagEvent>();
    visitor.query::<ListFlagTestVisitors>();
    visitor.command::<NoteFlagsShown>();
    visitor.query::<GetFlagUse>();
    visitor.query::<ListFlagTriggers>();
    visitor.command::<CreateFlagTrigger>();
    visitor.command::<RemoveFlagTrigger>();
}

fn imports(visitor: &mut impl Visit) {
    visitor.query::<ListExports>();
    visitor.query::<ReadExport>();
    visitor.query::<ReadAllTables>();
    visitor.command::<StartExport>();
    visitor.query::<GetImport>();
    visitor.query::<ListImportRows>();
    visitor.query::<GetPractice>();
    visitor.command::<ExplainDifference>();
    visitor.query::<ListPastVisits>();
    visitor.command::<StartImport>();
    visitor.command::<ConnectOldSystem>();
    visitor.command::<DisconnectOldSystem>();
    visitor.command::<HearOldSystem>();
    visitor.command::<MakeAnswerKey>();
    visitor.command::<EndAnswerKey>();
    visitor.command::<StartImportFile>();
    visitor.command::<SetImportFile>();
    visitor.command::<DecideImportNames>();
    visitor.command::<RunImport>();
    visitor.command::<CutOver>();
}

fn people(visitor: &mut impl Visit) {
    visitor.query::<ListPeople>();
    visitor.query::<GetPerson>();
    visitor.command::<CreatePerson>();
    visitor.command::<ChangePerson>();
    visitor.command::<ArchivePerson>();
    visitor.command::<RestorePerson>();
    visitor.command::<AddContact>();
    visitor.command::<RemoveContact>();
    visitor.command::<LetClientIn>();
    visitor.command::<MakeMainContact>();
    visitor.command::<SetGuardian>();
    visitor.command::<RemoveGuardian>();
    visitor.query::<ListTags>();
    visitor.command::<CreateTag>();
    visitor.command::<ChangeTag>();
    visitor.command::<ArchiveTag>();
    visitor.command::<TagPerson>();
    visitor.query::<GetClientHistory>();
    visitor.query::<ListNotes>();
    visitor.query::<ListDoubles>();
    visitor.query::<CompareRecords>();
    visitor.command::<JoinRecords>();
    visitor.command::<KeepApart>();
    visitor.query::<LookAtErasure>();
    visitor.command::<ErasePerson>();
    visitor.query::<ListErasures>();
    visitor.command::<WriteNote>();
    visitor.command::<ChangeNote>();
    visitor.command::<RemoveNote>();
    visitor.command::<UntagPerson>();
}

fn accounts(visitor: &mut impl Visit) {
    visitor.query::<ListAccounts>();
    visitor.query::<GetAccount>();
    visitor.command::<SignOutPerson>();
    visitor.command::<BlockSignIn>();
    visitor.command::<AllowSignIn>();
    visitor.command::<ResetSecondFactor>();
}

fn schedule(visitor: &mut impl Visit) {
    visitor.query::<ListInstructors>();
    visitor.query::<ListStaff>();
    visitor.command::<SetInstructor>();
    visitor.query::<GetSchedule>();
    visitor.query::<GetOfficeSchedule>();
    visitor.command::<CreateSession>();
    visitor.command::<ChangeSession>();
    visitor.command::<OpenSession>();
    visitor.command::<CancelSession>();
    visitor.query::<ListSubstitutions>();
    visitor.command::<AskForSubstitute>();
    visitor.command::<AnswerSubstitute>();
    visitor.command::<DecideSubstitute>();
    visitor.command::<StopSubstitute>();
    visitor.query::<GetSubstituteRules>();
    visitor.command::<SetSubstituteRules>();
    visitor.query::<GetDeskRules>();
    visitor.command::<SetDeskRules>();
    visitor.query::<ListTeachers>();
    visitor.command::<SetServiceTeachers>();
    visitor.query::<ListCourses>();
    visitor.query::<ListCourseRuns>();
    visitor.query::<ListCoursePeople>();
    visitor.command::<CreateCourseRun>();
    visitor.command::<ChangeCourseRun>();
    visitor.command::<AddCourseSession>();
    visitor.command::<OpenCourseRun>();
    visitor.command::<CancelCourseRun>();
    visitor.command::<LeaveCourse>();
    visitor.query::<ListSeries>();
    visitor.query::<GetSeriesReach>();
    visitor.command::<CreateSeries>();
    visitor.command::<ChangeSeries>();
    visitor.command::<EndSeries>();
}

/// The input of an action, still as text.
#[derive(Clone, Copy, Debug)]
pub enum Input<'a> {
    Json(&'a str),
    /// The part of an address after the `?`, such as `search=ana&limit=20`.
    Pairs(&'a str),
}

/// What came with a request.
#[derive(Clone, Copy, Debug)]
pub struct Sent<'a> {
    pub input: Input<'a>,
    pub idempotency_key: Option<&'a str>,
}

/// An answer, or the problem and what to write in the log.
pub type Outcome = Result<Answer, Failed>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// JSON.
    pub body: String,
    pub session: SessionChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub problem: Problem,
    /// What broke, when it was not the caller's doing. For the log only.
    pub cause: Option<DbFault>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Query,
    Command,
}

pub type Step = fn(&dyn Repos, &Ask<'_>, &str) -> Result<Stepped, Stop>;

/// An action whose types are hidden, so all of them fit in one table.
#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub facts: Facts,
    pub kind: Kind,
    pub run: fn(&dyn Store, &Ask<'_>, Sent<'_>) -> Outcome,
    /// The same inside a transaction that others share. A query has none.
    pub step: Option<Step>,
    /// An input that fits, as JSON.
    pub example: fn() -> String,
}

/// The action at an address, if there is one.
pub fn find(kind: Kind, path: &str) -> Option<Action> {
    all()
        .into_iter()
        .find(|action| action.kind == kind && action.facts.path == path)
}

fn written(example: &impl Serialize) -> String {
    serde_json::to_string(example).unwrap_or_default()
}

struct Table(Vec<Action>);

impl Visit for Table {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.0.push(Action {
            facts: Q::FACTS,
            kind: Kind::Query,
            run: run::answer::<Q>,
            step: None,
            example: || written(&Q::example()),
        });
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        self.0.push(Action {
            facts: C::FACTS,
            kind: Kind::Command,
            run: run::execute::<C>,
            step: Some(run::step::<C>),
            example: || written(&C::example()),
        });
    }
}

/// Every action, ready to run.
pub fn all() -> Vec<Action> {
    let mut table = Table(Vec::new());
    visit(&mut table);
    table.0
}

/// What takes in or gives out a file, so it is no command and no query, with what it asks for.
pub fn with_files() -> [(Facts, Need); 13] {
    [
        (files::PART_FACTS, crate::imports::runs_it()),
        (media::UPLOAD, crate::marketing::makes()),
        (media::SHOW, crate::marketing::makes()),
        (small::UPLOAD, crate::marketing::makes()),
        (clips::PART_FACTS, crate::marketing::makes()),
        (clips::FINISH_FACTS, crate::marketing::makes()),
        (photos::UPLOAD, photos::keeps()),
        (photos::SHOW, photos::sees()),
        (photos::UPLOAD_MINE, Need::SignedIn),
        (photos::SHOW_MINE, Need::SignedIn),
        (scans::UPLOAD, scans::scans()),
        (scans::SHOW, scans::shows()),
        (scans::SHOW_MINE, Need::SignedIn),
    ]
}
