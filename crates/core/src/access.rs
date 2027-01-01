//! Who may do what. The one rule that every command and query passes.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{ApiGrant, Id, Person, Site, SiteSession, Studio};
pub use crate::role::{HeldRole, Permission, Role, RoleAt};

/// Where something is: in one studio, or in the company as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Company,
    Studio(Id<Studio>),
}

impl Scope {
    /// The whole company covers each studio, never the other way round.
    pub fn covers(&self, other: &Self) -> bool {
        *self == Self::Company || self == other
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    Usual,
    /// Signed in a short time ago, by one factor.
    Fresh,
    /// A short time ago, by all that this person must show before a serious step.
    Strong,
}

/// What a person can grant to an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApiScope {
    ReadPublic,
    ReadStudio,
    ReadPeople,
    ReadSensitive,
    ReadMoney,
    Draft,
    EditSite,
    EditOffer,
    EditSchedule,
    EditPeople,
    BookForPeople,
    Publish,
    SendMessages,
    MoveMoney,
    MySchedule,
    BookForMe,
}

impl ApiScope {
    pub const ALL: [Self; 16] = [
        Self::ReadPublic,
        Self::ReadStudio,
        Self::ReadPeople,
        Self::ReadSensitive,
        Self::ReadMoney,
        Self::Draft,
        Self::EditSite,
        Self::EditOffer,
        Self::EditSchedule,
        Self::EditPeople,
        Self::BookForPeople,
        Self::Publish,
        Self::SendMessages,
        Self::MoveMoney,
        Self::MySchedule,
        Self::BookForMe,
    ];

    /// Of use only to someone who works here.
    pub fn is_for_staff(self) -> bool {
        !matches!(self, Self::ReadPublic | Self::MySchedule | Self::BookForMe)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Actor {
    /// Nobody has signed in.
    Visitor,
    Person {
        id: Id<Person>,
        /// The roles that count in this sign-in.
        roles: Vec<RoleAt>,
        /// Roles they hold that do not count in this sign-in, because it showed only one factor. Beside
        /// roles that do count, it is a sign-in with a PIN at the desk: [`Actor::is_at_desk`].
        held_back: Vec<RoleAt>,
        strength: Strength,
    },
    /// Acts for a person, with less power than the person.
    Agent {
        person: Id<Person>,
        roles: Vec<RoleAt>,
        /// Roles of their person that do not count, because that person has no second factor.
        held_back: Vec<RoleAt>,
        grant: Id<ApiGrant>,
        scopes: Vec<ApiScope>,
    },
    /// Signed in on a website of the studio. A client there, whatever roles the person has.
    OnSite {
        person: Id<Person>,
        site: Id<Site>,
        session: Id<SiteSession>,
    },
    /// Openmind itself, when a time has come. It runs no commands.
    Job(OwnWork),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnWork {
    RemindToPost,
    /// What `openmind_app::jobs` runs.
    TimedJobs,
    /// Follows a payment by card until it is over.
    FollowPayments,
    /// Sends an approved email to a group of clients.
    SendCampaigns,
    /// Turns a flag on or off, because another service called the address for it.
    PullFlagTriggers,
    /// Hears from an email service what became of an email.
    HearOfMail,
    /// Sends texts, and learns there that someone wants no more.
    SendTexts,
    /// Looks after videos and live rooms at the service that has them.
    TendOnline,
}

impl OwnWork {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RemindToPost => "remind_to_post",
            Self::TimedJobs => "timed_jobs",
            Self::FollowPayments => "follow_payments",
            Self::SendCampaigns => "send_campaigns",
            Self::PullFlagTriggers => "pull_flag_triggers",
            Self::HearOfMail => "hear_of_mail",
            Self::SendTexts => "send_texts",
            Self::TendOnline => "tend_online",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    Public,
    /// Anyone who has signed in. For actions about the caller alone.
    SignedIn,
    /// That person alone. Every use here is about someone's work as an instructor, so a held-back
    /// sign-in is refused with [`Denied::SecondFactor`].
    Own(Id<Person>),
    Can(Permission, Scope),
    /// In at least one studio. For what belongs to no studio, such as the people of the company.
    CanSomewhere(Permission),
    AnyOf(Vec<Self>),
    /// The same, and a sign-in of a short time ago. For changing how one signs in.
    Fresh(Box<Self>),
    /// The same, and a strong sign-in. An agent can never meet it.
    Strong(Box<Self>),
}

impl Need {
    /// Only a person can meet it, by signing in again.
    pub fn asks_for_a_sign_in(&self) -> bool {
        match self {
            Self::Fresh(_) | Self::Strong(_) => true,
            Self::AnyOf(needs) => needs.iter().all(Self::asks_for_a_sign_in),
            Self::Public
            | Self::SignedIn
            | Self::Own(_)
            | Self::Can(..)
            | Self::CanSomewhere(_) => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    SignIn,
    FreshSignIn,
    StrongSignIn,
    NotAllowed,
    /// Their role would allow it, once this sign-in showed two factors.
    SecondFactor,
    /// The person could do it, but not through an agent.
    PersonOnly,
}

impl Actor {
    /// Whether they have a role here, counting or held back.
    pub fn works_here(&self) -> bool {
        match self {
            Self::Person {
                roles, held_back, ..
            }
            | Self::Agent {
                roles, held_back, ..
            } => !roles.is_empty() || !held_back.is_empty(),
            Self::Visitor | Self::OnSite { .. } | Self::Job(_) => false,
        }
    }

    /// Whether their roles are held back until this sign-in shows a second factor.
    pub fn is_held_back(&self) -> bool {
        match self {
            Self::Person { held_back, .. } | Self::Agent { held_back, .. } => !held_back.is_empty(),
            Self::Visitor | Self::OnSite { .. } | Self::Job(_) => false,
        }
    }

    /// Whether they came in with a PIN at a computer of the front desk. Then only the work at that desk
    /// is open, and nothing of their own.
    pub fn is_at_desk(&self) -> bool {
        matches!(self, Self::Person { roles, held_back, .. }
            if !roles.is_empty() && !held_back.is_empty())
    }

    pub fn meets(&self, need: &Need) -> Result<(), Denied> {
        match need {
            Need::Public => Ok(()),
            Need::SignedIn if self.is_at_desk() => Err(Denied::SecondFactor),
            Need::SignedIn => self.when(|_, _| true),
            Need::Own(person) => match self.when(|id, _| id == person) {
                Ok(()) if self.is_held_back() => Err(Denied::SecondFactor),
                other => other,
            },
            Need::Can(permission, scope) => {
                self.when(|_, roles| roles.iter().any(|held| held.gives(*permission, scope)))
            }
            Need::CanSomewhere(permission) => {
                self.when(|_, roles| roles.iter().any(|held| held.role.holds(*permission)))
            }
            Need::AnyOf(needs) => self.meets_one(needs),
            Need::Fresh(need) => self
                .meets(need)
                .and_then(|()| self.is_at_least(Strength::Fresh, Denied::FreshSignIn)),
            Need::Strong(need) => self
                .meets(need)
                .and_then(|()| self.is_at_least(Strength::Strong, Denied::StrongSignIn)),
        }
    }

    fn when(&self, fits: impl Fn(&Id<Person>, &[RoleAt]) -> bool) -> Result<(), Denied> {
        match self {
            Self::Visitor => Err(Denied::SignIn),
            Self::Job(_) => Err(Denied::NotAllowed),
            Self::Person {
                id,
                roles,
                held_back,
                ..
            }
            | Self::Agent {
                person: id,
                roles,
                held_back,
                ..
            } => {
                if fits(id, roles) {
                    return Ok(());
                }
                if fits(id, held_back) {
                    return Err(Denied::SecondFactor);
                }
                Err(Denied::NotAllowed)
            }
            Self::OnSite { person, .. } => {
                fits(person, &[]).then_some(()).ok_or(Denied::NotAllowed)
            }
        }
    }

    /// The first refusal is the one to tell, so the most usual need stands first. A second factor
    /// wins over a plain refusal, wherever it stands.
    fn meets_one(&self, needs: &[Need]) -> Result<(), Denied> {
        let mut first = None;
        let mut second_factor = false;
        for need in needs {
            match self.meets(need) {
                Ok(()) => return Ok(()),
                Err(Denied::SecondFactor) => second_factor = true,
                Err(denied) => {
                    first.get_or_insert(denied);
                }
            }
        }
        match first {
            Some(Denied::NotAllowed) | None if second_factor => Err(Denied::SecondFactor),
            Some(denied) => Err(denied),
            None => Err(Denied::NotAllowed),
        }
    }

    fn is_at_least(&self, least: Strength, denied: Denied) -> Result<(), Denied> {
        match self {
            Self::Visitor => Err(Denied::SignIn),
            Self::Agent { .. } | Self::Job(_) => Err(Denied::PersonOnly),
            // Nobody can show more there than the code from their mailbox.
            Self::OnSite { .. } => Err(Denied::NotAllowed),
            Self::Person { strength, .. } if *strength >= least => Ok(()),
            Self::Person { .. } => Err(denied),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{Kind, id_text};

    fn id<K: Kind>(number: u64) -> Id<K> {
        id_text(K::PREFIX, number, [0; 10]).parse().unwrap()
    }

    fn person(number: u64, roles: &[(Role, Scope)], strength: Strength) -> Actor {
        let roles = roles
            .iter()
            .map(|(role, at)| RoleAt {
                role: HeldRole::Named(*role),
                at: at.clone(),
            })
            .collect();
        Actor::Person {
            id: id(number),
            roles,
            held_back: Vec::new(),
            strength,
        }
    }

    fn held_back(number: u64, roles: &[(Role, Scope)], strength: Strength) -> Actor {
        let roles = roles
            .iter()
            .map(|(role, at)| RoleAt {
                role: HeldRole::Named(*role),
                at: at.clone(),
            })
            .collect();
        Actor::Person {
            id: id(number),
            roles: Vec::new(),
            held_back: roles,
            strength,
        }
    }

    /// A new scope does not compile here until it has a place, and then it must be in the list.
    #[test]
    fn the_list_of_scopes_is_whole() {
        let place = |scope: ApiScope| match scope {
            ApiScope::ReadPublic => 0,
            ApiScope::ReadStudio => 1,
            ApiScope::ReadPeople => 2,
            ApiScope::ReadSensitive => 3,
            ApiScope::ReadMoney => 4,
            ApiScope::Draft => 5,
            ApiScope::EditSite => 6,
            ApiScope::EditOffer => 7,
            ApiScope::EditSchedule => 8,
            ApiScope::EditPeople => 9,
            ApiScope::BookForPeople => 10,
            ApiScope::Publish => 11,
            ApiScope::SendMessages => 12,
            ApiScope::MoveMoney => 13,
            ApiScope::MySchedule => 14,
            ApiScope::BookForMe => 15,
        };
        let places: Vec<_> = ApiScope::ALL.into_iter().map(place).collect();
        assert_eq!(places, (0..16).collect::<Vec<_>>());
    }

    fn edit(scope: Scope) -> Need {
        Need::Can(Permission::CompanyEdit, scope)
    }

    #[test]
    fn a_role_counts_only_where_it_is_held() {
        let (here, there) = (Scope::Studio(id(1)), Scope::Studio(id(2)));
        let everywhere = person(1, &[(Role::Owner, Scope::Company)], Strength::Usual);
        let only_here = person(1, &[(Role::Owner, here.clone())], Strength::Usual);
        for scope in [Scope::Company, here.clone(), there.clone()] {
            assert_eq!(everywhere.meets(&edit(scope)), Ok(()));
        }
        assert_eq!(only_here.meets(&edit(here)), Ok(()));
        for scope in [Scope::Company, there] {
            assert_eq!(only_here.meets(&edit(scope)), Err(Denied::NotAllowed));
        }
    }

    #[test]
    fn what_belongs_to_no_studio_is_open_to_the_staff_of_each() {
        let need = Need::CanSomewhere(Permission::PeopleView);
        let desk = [(Role::FrontDesk, Scope::Studio(id(1)))];
        assert_eq!(person(1, &desk, Strength::Usual).meets(&need), Ok(()));
        let client = person(1, &[], Strength::Usual);
        assert_eq!(client.meets(&need), Err(Denied::NotAllowed));
    }

    #[test]
    fn a_strong_need_asks_first_whether_the_person_may_at_all() {
        let need = Need::Strong(Box::new(edit(Scope::Company)));
        let owner = [(Role::Owner, Scope::Company)];
        assert_eq!(Actor::Visitor.meets(&need), Err(Denied::SignIn));
        assert_eq!(
            person(1, &[], Strength::Strong).meets(&need),
            Err(Denied::NotAllowed)
        );
        assert_eq!(
            person(1, &owner, Strength::Usual).meets(&need),
            Err(Denied::StrongSignIn)
        );
        assert_eq!(person(1, &owner, Strength::Strong).meets(&need), Ok(()));
    }

    #[test]
    fn a_fresh_sign_in_is_less_than_a_strong_one() {
        let fresh = Need::Fresh(Box::new(Need::SignedIn));
        let strong = Need::Strong(Box::new(Need::SignedIn));
        for (strength, is_fresh, is_strong) in [
            (
                Strength::Usual,
                Err(Denied::FreshSignIn),
                Err(Denied::StrongSignIn),
            ),
            (Strength::Fresh, Ok(()), Err(Denied::StrongSignIn)),
            (Strength::Strong, Ok(()), Ok(())),
        ] {
            let person = person(1, &[], strength);
            assert_eq!(person.meets(&fresh), is_fresh);
            assert_eq!(person.meets(&strong), is_strong);
        }
    }

    #[test]
    fn an_agent_never_counts_as_a_strong_sign_in() {
        let agent = Actor::Agent {
            person: id(1),
            roles: vec![RoleAt {
                role: HeldRole::Named(Role::Owner),
                at: Scope::Company,
            }],
            held_back: Vec::new(),
            grant: id(1),
            scopes: vec![],
        };
        assert_eq!(agent.meets(&edit(Scope::Company)), Ok(()));
        assert_eq!(
            agent.meets(&Need::Strong(Box::new(edit(Scope::Company)))),
            Err(Denied::PersonOnly)
        );
    }

    fn held_back_agent(number: u64, roles: &[(Role, Scope)]) -> Actor {
        let held_back = roles
            .iter()
            .map(|(role, at)| RoleAt {
                role: HeldRole::Named(*role),
                at: at.clone(),
            })
            .collect();
        Actor::Agent {
            person: id(number),
            roles: Vec::new(),
            held_back,
            grant: id(1),
            scopes: vec![],
        }
    }

    #[test]
    fn an_agent_whose_person_has_no_second_factor_is_held_back() {
        let owner = [(Role::Owner, Scope::Company)];
        let agent = held_back_agent(1, &owner);
        assert!(agent.is_held_back() && agent.works_here());
        assert_eq!(
            agent.meets(&edit(Scope::Company)),
            Err(Denied::SecondFactor)
        );
        assert_eq!(
            agent.meets(&Need::CanSomewhere(Permission::PeopleView)),
            Err(Denied::SecondFactor)
        );
    }

    #[test]
    fn a_held_back_agent_gets_second_factor_for_its_own_person_or_any_of() {
        let owner = [(Role::Owner, Scope::Company)];
        let agent = held_back_agent(1, &owner);
        assert_eq!(agent.meets(&Need::Own(id(1))), Err(Denied::SecondFactor));
        let need = Need::AnyOf(vec![Need::Own(id(2)), edit(Scope::Company)]);
        assert_eq!(agent.meets(&need), Err(Denied::SecondFactor));
    }

    #[test]
    fn a_job_meets_no_need_but_a_public_one() {
        let job = Actor::Job(OwnWork::RemindToPost);
        assert_eq!(job.meets(&Need::Public), Ok(()));
        assert_eq!(job.meets(&Need::SignedIn), Err(Denied::NotAllowed));
        assert_eq!(job.meets(&edit(Scope::Company)), Err(Denied::NotAllowed));
    }

    #[test]
    fn signed_in_is_everyone_but_a_visitor() {
        assert_eq!(Actor::Visitor.meets(&Need::SignedIn), Err(Denied::SignIn));
        let client = person(1, &[], Strength::Usual);
        assert_eq!(client.meets(&Need::SignedIn), Ok(()));
    }

    #[test]
    fn one_of_several_needs_is_enough() {
        let need = Need::AnyOf(vec![Need::Own(id(1)), edit(Scope::Company)]);
        assert_eq!(person(1, &[], Strength::Usual).meets(&need), Ok(()));
        assert_eq!(
            person(2, &[(Role::Admin, Scope::Company)], Strength::Usual).meets(&need),
            Ok(())
        );
        assert_eq!(
            person(2, &[], Strength::Usual).meets(&need),
            Err(Denied::NotAllowed)
        );
        assert_eq!(
            Actor::Visitor.meets(&Need::AnyOf(vec![])),
            Err(Denied::NotAllowed)
        );
    }

    #[test]
    fn a_held_back_role_counts_once_a_second_factor_is_shown() {
        let owner = [(Role::Owner, Scope::Company)];
        let held = held_back(1, &owner, Strength::Fresh);
        assert!(held.is_held_back() && held.works_here());
        assert_eq!(held.meets(&edit(Scope::Company)), Err(Denied::SecondFactor));
        assert_eq!(
            held.meets(&Need::Can(Permission::ScheduleView, Scope::Studio(id(1)))),
            Err(Denied::SecondFactor)
        );
        assert_eq!(
            held.meets(&Need::CanSomewhere(Permission::PeopleView)),
            Err(Denied::SecondFactor)
        );
    }

    #[test]
    fn a_held_back_role_meets_a_need_of_its_own_person_only_with_two_factors() {
        let owner = [(Role::Owner, Scope::Company)];
        let held = held_back(1, &owner, Strength::Fresh);
        assert_eq!(held.meets(&Need::Own(id(1))), Err(Denied::SecondFactor));
        assert_eq!(held.meets(&Need::Own(id(2))), Err(Denied::NotAllowed));
        assert_eq!(held.meets(&Need::SignedIn), Ok(()));
        assert_eq!(
            held.meets(&Need::Fresh(Box::new(edit(Scope::Company)))),
            Err(Denied::SecondFactor)
        );
        assert_eq!(
            held.meets(&Need::Strong(Box::new(edit(Scope::Company)))),
            Err(Denied::SecondFactor)
        );
    }

    #[test]
    fn a_held_back_role_at_another_studio_does_not_count() {
        let (here, there) = (Scope::Studio(id(1)), Scope::Studio(id(2)));
        let only_here = held_back(1, &[(Role::FrontDesk, here.clone())], Strength::Fresh);
        assert_eq!(
            only_here.meets(&Need::Can(Permission::ScheduleView, here)),
            Err(Denied::SecondFactor)
        );
        assert_eq!(
            only_here.meets(&Need::Can(Permission::ScheduleView, there)),
            Err(Denied::NotAllowed)
        );
    }

    #[test]
    fn a_held_back_person_is_still_signed_in_and_may_be_fresh() {
        let held = held_back(1, &[(Role::Owner, Scope::Company)], Strength::Fresh);
        assert_eq!(
            held.meets(&Need::Strong(Box::new(Need::SignedIn))),
            Err(Denied::StrongSignIn)
        );
        assert_eq!(held.meets(&Need::Fresh(Box::new(Need::SignedIn))), Ok(()));
    }

    #[test]
    fn at_the_desk_only_its_work_is_open() {
        let here = Scope::Studio(id(1));
        let role = |role, at| RoleAt {
            role: HeldRole::Named(role),
            at,
        };
        let desk = Actor::Person {
            id: id(1),
            roles: vec![role(Role::FrontDesk, here.clone())],
            held_back: vec![role(Role::Manager, here.clone())],
            strength: Strength::Usual,
        };
        let can = |permission| Need::Can(permission, here.clone());
        assert!(desk.is_at_desk() && desk.works_here());
        assert_eq!(desk.meets(&can(Permission::BookingsEdit)), Ok(()));
        for more in [
            can(Permission::MoneyRefund),
            Need::SignedIn,
            Need::Own(id(1)),
            Need::Strong(Box::new(Need::SignedIn)),
        ] {
            assert_eq!(desk.meets(&more), Err(Denied::SecondFactor), "{more:?}");
        }
        assert_eq!(desk.meets(&edit(Scope::Company)), Err(Denied::NotAllowed));
        let owner = [(Role::Owner, Scope::Company)];
        assert!(!held_back(1, &owner, Strength::Usual).is_at_desk());
        assert!(!person(1, &owner, Strength::Usual).is_at_desk());
    }

    #[test]
    fn a_second_factor_wins_over_a_plain_refusal() {
        let owner = [(Role::Owner, Scope::Company)];
        let held = held_back(1, &owner, Strength::Fresh);
        let plain = edit(Scope::Company);
        let first = Need::AnyOf(vec![Need::Own(id(2)), plain.clone()]);
        let last = Need::AnyOf(vec![plain.clone(), Need::Own(id(2))]);
        assert_eq!(held.meets(&first), Err(Denied::SecondFactor));
        assert_eq!(held.meets(&last), Err(Denied::SecondFactor));
        let desk = held_back(
            1,
            &[(Role::FrontDesk, Scope::Studio(id(1)))],
            Strength::Fresh,
        );
        let refused = Need::AnyOf(vec![Need::Own(id(2)), edit(Scope::Company)]);
        assert_eq!(desk.meets(&refused), Err(Denied::NotAllowed));
        assert_eq!(
            held.meets(&Need::AnyOf(vec![
                plain,
                Need::Fresh(Box::new(Need::Own(id(2))))
            ])),
            Err(Denied::SecondFactor)
        );
    }
}
