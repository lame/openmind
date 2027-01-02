//! The SQL behind [`openmind_ports::repos`].

use crate::ledger;
use openmind_ports::apart::Numbers;
use openmind_ports::database::{Database, DbFault, Sql};
use openmind_ports::effects::EffectRepo;
use openmind_ports::repos::accounts::AccountRepo;
use openmind_ports::repos::agents::AgentRepo;
use openmind_ports::repos::appointments::AppointmentRepo;
use openmind_ports::repos::arrivals::ArrivalRepo;
use openmind_ports::repos::auto_emails::AutoEmailRepo;
use openmind_ports::repos::backups::BackupRepo;
use openmind_ports::repos::balance::BalanceRepo;
use openmind_ports::repos::board::BoardRepo;
use openmind_ports::repos::board_emails::BoardEmailRepo;
use openmind_ports::repos::bookings::BookingRepo;
use openmind_ports::repos::books::BookRepo;
use openmind_ports::repos::campaigns::CampaignRepo;
use openmind_ports::repos::card_payments::CardPaymentRepo;
use openmind_ports::repos::card_readers::CardReaderRepo;
use openmind_ports::repos::card_refunds::CardRefundRepo;
use openmind_ports::repos::change_sets::ChangeSetRepo;
use openmind_ports::repos::codes::CodeRepo;
use openmind_ports::repos::connections::ConnectionRepo;
use openmind_ports::repos::consents::ConsentRepo;
use openmind_ports::repos::courses::CourseRepo;
use openmind_ports::repos::credit::CreditRepo;
use openmind_ports::repos::desk_computers::DeskComputerRepo;
use openmind_ports::repos::directory::DirectoryRepo;
use openmind_ports::repos::discounts::DiscountRepo;
use openmind_ports::repos::erasing::ErasingRepo;
use openmind_ports::repos::expenses::ExpenseRepo;
use openmind_ports::repos::experiments::{ExperimentRepo, LinkRepo};
use openmind_ports::repos::exports::ExportRepo;
use openmind_ports::repos::factors::FactorRepo;
use openmind_ports::repos::favorites::FavoriteRepo;
use openmind_ports::repos::feeds::FeedRepo;
use openmind_ports::repos::fees::FeeRepo;
use openmind_ports::repos::first_steps::FirstStepRepo;
use openmind_ports::repos::flag_plans::FlagPlanRepo;
use openmind_ports::repos::flag_tests::FlagTestRepo;
use openmind_ports::repos::flags::FlagRepo;
use openmind_ports::repos::forms::FormRepo;
use openmind_ports::repos::gift_cards::GiftCardRepo;
use openmind_ports::repos::history::HistoryRepo;
use openmind_ports::repos::homes::HomeRepo;
use openmind_ports::repos::imports::ImportRepo;
use openmind_ports::repos::jobs::JobRepo;
use openmind_ports::repos::joining::JoiningRepo;
use openmind_ports::repos::levels::LevelRepo;
use openmind_ports::repos::linked::{
    AudienceLinkRepo, CalendarLinkRepo, FolderFileRepo, LinkedRepo, OwnCalendarRepo,
};
use openmind_ports::repos::marketing::{MarketingRepo, PostRepo};
use openmind_ports::repos::media::{MediaRepo, UploadRepo};
use openmind_ports::repos::memberships::MembershipRepo;
use openmind_ports::repos::moves::MoveRepo;
use openmind_ports::repos::news::NewsRepo;
use openmind_ports::repos::notes::NoteRepo;
use openmind_ports::repos::old_answers::OldAnswerRepo;
use openmind_ports::repos::old_notices::OldNoticeRepo;
use openmind_ports::repos::older_browsers::OlderBrowserRepo;
use openmind_ports::repos::online::LiveRepo;
use openmind_ports::repos::openid::OpenIdRepo;
use openmind_ports::repos::orders::OrderRepo;
use openmind_ports::repos::outside::OutsideRepo;
use openmind_ports::repos::passes::PassRepo;
use openmind_ports::repos::pay::PayRepo;
use openmind_ports::repos::payment_box::PaymentBoxRepo;
use openmind_ports::repos::people::PeopleRepo;
use openmind_ports::repos::photos::PhotoRepo;
use openmind_ports::repos::places::PlaceRepo;
use openmind_ports::repos::practice::PracticeRepo;
use openmind_ports::repos::products::ProductRepo;
use openmind_ports::repos::referrals::ReferralRepo;
use openmind_ports::repos::report_emails::ReportEmailRepo;
use openmind_ports::repos::report_sales::ReportSalesRepo;
use openmind_ports::repos::reports::ReportRepo;
use openmind_ports::repos::requests::RequestRepo;
use openmind_ports::repos::saved_cards::SavedCardRepo;
use openmind_ports::repos::schedule::ScheduleRepo;
use openmind_ports::repos::services::ServiceRepo;
use openmind_ports::repos::sign_in::SignInRepo;
use openmind_ports::repos::site_sessions::SiteSessionRepo;
use openmind_ports::repos::sites::SiteRepo;
use openmind_ports::repos::standing::StandingRepo;
use openmind_ports::repos::started::StartedRepo;
use openmind_ports::repos::substitutes::SubstituteRepo;
use openmind_ports::repos::tags::TagRepo;
use openmind_ports::repos::team::TeamRepo;
use openmind_ports::repos::texts::TextRepo;
use openmind_ports::repos::time_cards::TimeCardRepo;
use openmind_ports::repos::try_out::TryOutRepo;
use openmind_ports::repos::variables::VariableRepo;
use openmind_ports::repos::videos::VideoRepo;
use openmind_ports::repos::watch::WatchRepo;
use openmind_ports::repos::webhooks::WebhookRepo;
use openmind_ports::repos::{CompanyRepo, Ending, EventRepo, ReceiptRepo, Repos, Store, Work};

mod accounts;
mod agents;
mod appointments;
mod arrivals;
mod audience;
mod auto_email_clients;
mod auto_emails;
mod back_there;
mod backups;
mod balance;
mod board;
mod board_emails;
mod bookings;
mod books;
mod campaigns;
mod card_payments;
mod card_readers;
mod card_refunds;
pub mod change_sets;
pub mod codes;
mod company;
mod connections;
mod consents;
mod courses;
mod credit;
mod desk_computers;
mod directory;
mod discounts;
pub(crate) mod effects;
mod erasing;
mod events;
mod expenses;
mod experiments;
mod exports;
mod factors;
mod favorites;
mod feeds;
mod fees;
mod first_steps;
mod flag_plans;
mod flag_tests;
mod flags;
mod folder;
mod forms;
mod gift_cards;
mod history;
mod homes;
mod imports;
mod jobs;
mod joining;
pub(crate) use jobs::STANDS_STILL;
mod levels;
mod linked;
mod links;
mod marketing;
mod media;
mod memberships;
pub(crate) mod moves;
mod news;
mod notes;
mod old_answers;
mod old_notices;
mod older_browsers;
mod online;
mod openid;
mod orders;
mod outside;
mod own_calendars;
mod passes;
mod passes_left;
mod pay;
mod payment_box;
mod people;
mod photos;
mod places;
mod posts;
mod practice;
mod products;
mod receipts;
mod referrals;
mod report_emails;
mod report_sales;
mod reports;
mod requests;
mod saved_cards;
mod schedule;
mod services;
mod sign_in;
mod site_sessions;
mod sites;
mod standing;
mod started;
mod substitutes;
mod tags;
mod team;
mod texts;
mod time_cards;
mod try_out;
mod variables;
mod videos;
mod watch;
mod webhooks;
mod words;

/// [`Store`] over any database.
#[derive(Debug)]
pub struct SqlStore<D>(pub D);

enum Left {
    Undone,
    Db(DbFault),
}

impl From<DbFault> for Left {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl<D: Database> Store for SqlStore<D> {
    fn change(&self, work: Work<'_, Ending>) -> Result<(), DbFault> {
        let left = ledger::change(&self.0, |tx| match work(&SqlRepos(tx))? {
            Ending::Keep => Ok(()),
            Ending::Undo => Err(Left::Undone),
        });
        match left {
            Ok(()) | Err(Left::Undone) => Ok(()),
            Err(Left::Db(fault)) => Err(fault),
        }
    }

    fn look(&self, work: Work<'_, ()>) -> Result<(), DbFault> {
        self.0.look(|tx| work(&SqlRepos(tx)))
    }
}

pub(crate) struct SqlRepos<'a, S>(pub(crate) &'a S);

impl<S: Sql> Repos for SqlRepos<'_, S> {
    fn numbers(&self) -> &dyn Numbers {
        self
    }
    fn agents(&self) -> &dyn AgentRepo {
        self
    }
    fn appointments(&self) -> &dyn AppointmentRepo {
        self
    }
    fn forms(&self) -> &dyn FormRepo {
        self
    }

    fn courses(&self) -> &dyn CourseRepo {
        self
    }
    fn news(&self) -> &dyn NewsRepo {
        self
    }
    fn homes(&self) -> &dyn HomeRepo {
        self
    }
    fn exports(&self) -> &dyn ExportRepo {
        self
    }
    fn practice(&self) -> &dyn PracticeRepo {
        self
    }
    fn old_answers(&self) -> &dyn OldAnswerRepo {
        self
    }
    fn old_notices(&self) -> &dyn OldNoticeRepo {
        self
    }
    fn imports(&self) -> &dyn ImportRepo {
        self
    }
    fn standing(&self) -> &dyn StandingRepo {
        self
    }
    fn requests(&self) -> &dyn RequestRepo {
        self
    }
    fn texts(&self) -> &dyn TextRepo {
        self
    }
    fn live(&self) -> &dyn LiveRepo {
        self
    }

    fn videos(&self) -> &dyn VideoRepo {
        self
    }

    fn substitutes(&self) -> &dyn SubstituteRepo {
        self
    }
    fn time_cards(&self) -> &dyn TimeCardRepo {
        self
    }
    fn expenses(&self) -> &dyn ExpenseRepo {
        self
    }
    fn favorites(&self) -> &dyn FavoriteRepo {
        self
    }

    fn pay(&self) -> &dyn PayRepo {
        self
    }

    fn board_emails(&self) -> &dyn BoardEmailRepo {
        self
    }

    fn board(&self) -> &dyn BoardRepo {
        self
    }
    fn bookings(&self) -> &dyn BookingRepo {
        self
    }
    fn balance(&self) -> &dyn BalanceRepo {
        self
    }
    fn credit(&self) -> &dyn CreditRepo {
        self
    }
    fn gift_cards(&self) -> &dyn GiftCardRepo {
        self
    }
    fn codes(&self) -> &dyn CodeRepo {
        self
    }
    fn discounts(&self) -> &dyn DiscountRepo {
        self
    }
    fn reports(&self) -> &dyn ReportRepo {
        self
    }
    fn report_sales(&self) -> &dyn ReportSalesRepo {
        self
    }
    fn report_emails(&self) -> &dyn ReportEmailRepo {
        self
    }

    fn older_browsers(&self) -> &dyn OlderBrowserRepo {
        self
    }
    fn first_steps(&self) -> &dyn FirstStepRepo {
        self
    }
    fn started(&self) -> &dyn StartedRepo {
        self
    }

    fn referrals(&self) -> &dyn ReferralRepo {
        self
    }
    fn fees(&self) -> &dyn FeeRepo {
        self
    }
    fn books(&self) -> &dyn BookRepo {
        self
    }
    fn backups(&self) -> &dyn BackupRepo {
        self
    }
    fn passes(&self) -> &dyn PassRepo {
        self
    }
    fn change_sets(&self) -> &dyn ChangeSetRepo {
        self
    }
    fn company(&self) -> &dyn CompanyRepo {
        self
    }
    fn card_payments(&self) -> &dyn CardPaymentRepo {
        self
    }

    fn card_readers(&self) -> &dyn CardReaderRepo {
        self
    }
    fn payment_box(&self) -> &dyn PaymentBoxRepo {
        self
    }

    fn card_refunds(&self) -> &dyn CardRefundRepo {
        self
    }
    fn connections(&self) -> &dyn ConnectionRepo {
        self
    }
    fn folder_files(&self) -> &dyn FolderFileRepo {
        self
    }

    fn audience_links(&self) -> &dyn AudienceLinkRepo {
        self
    }

    fn calendar_links(&self) -> &dyn CalendarLinkRepo {
        self
    }

    fn linked(&self) -> &dyn LinkedRepo {
        self
    }

    fn own_calendars(&self) -> &dyn OwnCalendarRepo {
        self
    }
    fn effects(&self) -> &dyn EffectRepo {
        self
    }
    fn events(&self) -> &dyn EventRepo {
        self
    }
    fn experiments(&self) -> &dyn ExperimentRepo {
        self
    }
    fn factors(&self) -> &dyn FactorRepo {
        self
    }
    fn levels(&self) -> &dyn LevelRepo {
        self
    }
    fn auto_emails(&self) -> &dyn AutoEmailRepo {
        self
    }
    fn campaigns(&self) -> &dyn CampaignRepo {
        self
    }
    fn consents(&self) -> &dyn ConsentRepo {
        self
    }
    fn flags(&self) -> &dyn FlagRepo {
        self
    }
    fn flag_tests(&self) -> &dyn FlagTestRepo {
        self
    }

    fn flag_plans(&self) -> &dyn FlagPlanRepo {
        self
    }
    fn feeds(&self) -> &dyn FeedRepo {
        self
    }
    fn links(&self) -> &dyn LinkRepo {
        self
    }

    fn arrivals(&self) -> &dyn ArrivalRepo {
        self
    }
    fn marketing(&self) -> &dyn MarketingRepo {
        self
    }
    fn media(&self) -> &dyn MediaRepo {
        self
    }
    fn photos(&self) -> &dyn PhotoRepo {
        self
    }
    fn outside(&self) -> &dyn OutsideRepo {
        self
    }
    fn people(&self) -> &dyn PeopleRepo {
        self
    }
    fn posts(&self) -> &dyn PostRepo {
        self
    }
    fn receipts(&self) -> &dyn ReceiptRepo {
        self
    }
    fn places(&self) -> &dyn PlaceRepo {
        self
    }
    fn jobs(&self) -> &dyn JobRepo {
        self
    }
    fn saved_cards(&self) -> &dyn SavedCardRepo {
        self
    }
    fn schedule(&self) -> &dyn ScheduleRepo {
        self
    }
    fn memberships(&self) -> &dyn MembershipRepo {
        self
    }
    fn orders(&self) -> &dyn OrderRepo {
        self
    }
    fn products(&self) -> &dyn ProductRepo {
        self
    }

    fn services(&self) -> &dyn ServiceRepo {
        self
    }
    fn sign_in(&self) -> &dyn SignInRepo {
        self
    }
    fn moves(&self) -> &dyn MoveRepo {
        self
    }
    fn try_out(&self) -> &dyn TryOutRepo {
        self
    }

    fn watch(&self) -> &dyn WatchRepo {
        self
    }
    fn webhooks(&self) -> &dyn WebhookRepo {
        self
    }

    fn variables(&self) -> &dyn VariableRepo {
        self
    }

    fn sites(&self) -> &dyn SiteRepo {
        self
    }
    fn site_sessions(&self) -> &dyn SiteSessionRepo {
        self
    }
    fn openid(&self) -> &dyn OpenIdRepo {
        self
    }
    fn accounts(&self) -> &dyn AccountRepo {
        self
    }
    fn desk_computers(&self) -> &dyn DeskComputerRepo {
        self
    }

    fn directory(&self) -> &dyn DirectoryRepo {
        self
    }
    fn tags(&self) -> &dyn TagRepo {
        self
    }
    fn notes(&self) -> &dyn NoteRepo {
        self
    }
    fn joining(&self) -> &dyn JoiningRepo {
        self
    }
    fn erasing(&self) -> &dyn ErasingRepo {
        self
    }
    fn history(&self) -> &dyn HistoryRepo {
        self
    }
    fn uploads(&self) -> &dyn UploadRepo {
        self
    }
    fn team(&self) -> &dyn TeamRepo {
        self
    }
    fn aside(&self, work: Work<'_, ()>) -> Result<(), DbFault> {
        self.0.aside(|tx| work(&SqlRepos(tx)))
    }
}
