//! What someone who works here may do, and who may let them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::access::Scope;
use crate::id::{CustomRole, Id};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Admin,
    Manager,
    FrontDesk,
    Instructor,
    Bookkeeper,
    Marketer,
}

/// What a role can hold. Each one comes with the first command that needs it.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum Permission {
    #[serde(rename = "company.edit")]
    CompanyEdit,
    #[serde(rename = "connections.edit")]
    ConnectionsEdit,
    #[serde(rename = "roles.edit")]
    RolesEdit,
    /// Backups.
    #[serde(rename = "upkeep.act")]
    UpkeepAct,
    #[serde(rename = "schedule.view")]
    ScheduleView,
    #[serde(rename = "schedule.edit")]
    ScheduleEdit,
    #[serde(rename = "offer.edit")]
    OfferEdit,
    #[serde(rename = "people.view")]
    PeopleView,
    #[serde(rename = "people.edit")]
    PeopleEdit,
    /// Read what clients said about their health.
    #[serde(rename = "people.sensitive")]
    PeopleSensitive,
    /// Book and cancel for clients, and check them in.
    #[serde(rename = "bookings.edit")]
    BookingsEdit,
    /// Give, freeze, change and end passes.
    #[serde(rename = "passes.adjust")]
    PassesAdjust,
    /// Sell at the desk.
    #[serde(rename = "sales.create")]
    SalesCreate,
    #[serde(rename = "money.refund")]
    MoneyRefund,
    #[serde(rename = "money.view")]
    MoneyView,
    #[serde(rename = "money.edit")]
    MoneyEdit,
    /// How many came, who comes back, and how full the classes are.
    #[serde(rename = "reports.view")]
    ReportsView,
    #[serde(rename = "marketing.edit")]
    MarketingEdit,
    #[serde(rename = "marketing.approve")]
    MarketingApprove,
    /// See the board of a studio, and work with its tasks.
    #[serde(rename = "tasks.edit")]
    TasksEdit,
    /// Finish what someone has to look at first, and choose the lanes and kinds of task.
    #[serde(rename = "tasks.approve")]
    TasksApprove,
    /// See the time cards of others, and what is to be paid.
    #[serde(rename = "team.view")]
    TeamView,
    /// Write on the time cards of others, approve them, and say how much someone should work.
    #[serde(rename = "team.edit")]
    TeamEdit,
    /// See what others are paid.
    #[serde(rename = "pay.view")]
    PayView,
    /// Say what someone is paid, release statements, and say that they were paid.
    #[serde(rename = "pay.edit")]
    PayEdit,
}

impl Permission {
    pub const ALL: [Self; 25] = [
        Self::CompanyEdit,
        Self::ConnectionsEdit,
        Self::RolesEdit,
        Self::UpkeepAct,
        Self::ScheduleView,
        Self::ScheduleEdit,
        Self::OfferEdit,
        Self::PeopleView,
        Self::PeopleEdit,
        Self::PeopleSensitive,
        Self::BookingsEdit,
        Self::PassesAdjust,
        Self::SalesCreate,
        Self::MoneyRefund,
        Self::MoneyView,
        Self::MoneyEdit,
        Self::ReportsView,
        Self::MarketingEdit,
        Self::MarketingApprove,
        Self::TasksEdit,
        Self::TasksApprove,
        Self::TeamView,
        Self::TeamEdit,
        Self::PayView,
        Self::PayEdit,
    ];

    /// Only for owners and admins, because whoever holds it could soon hold all the others.
    pub fn is_for_administrators(self) -> bool {
        match self {
            Self::CompanyEdit | Self::ConnectionsEdit | Self::RolesEdit | Self::UpkeepAct => true,
            Self::ScheduleView
            | Self::ScheduleEdit
            | Self::OfferEdit
            | Self::PeopleView
            | Self::PeopleEdit
            | Self::PeopleSensitive
            | Self::BookingsEdit
            | Self::PassesAdjust
            | Self::SalesCreate
            | Self::MoneyRefund
            | Self::MoneyView
            | Self::MoneyEdit
            | Self::ReportsView
            | Self::MarketingEdit
            | Self::MarketingApprove
            | Self::TasksEdit
            | Self::TasksApprove
            | Self::TeamView
            | Self::TeamEdit
            | Self::PayView
            | Self::PayEdit => false,
        }
    }
}

impl Role {
    pub const ALL: [Self; 7] = [
        Self::Owner,
        Self::Admin,
        Self::Manager,
        Self::FrontDesk,
        Self::Instructor,
        Self::Bookkeeper,
        Self::Marketer,
    ];

    /// The table of docs/design/06-api.md, "Roles".
    pub fn holds(self, permission: Permission) -> bool {
        if self.is_administrator() {
            return true;
        }
        match permission {
            Permission::CompanyEdit
            | Permission::ConnectionsEdit
            | Permission::RolesEdit
            | Permission::UpkeepAct => false,
            // Everyone who works here has something to do.
            Permission::TasksEdit => true,
            Permission::ScheduleView => self != Self::Bookkeeper,
            Permission::MarketingEdit => matches!(self, Self::Manager | Self::Marketer),
            Permission::ScheduleEdit
            | Permission::OfferEdit
            | Permission::PassesAdjust
            | Permission::PeopleSensitive
            | Permission::MarketingApprove
            | Permission::TasksApprove
            | Permission::TeamEdit => self == Self::Manager,
            Permission::PeopleView
            | Permission::PeopleEdit
            | Permission::BookingsEdit
            | Permission::SalesCreate => matches!(self, Self::Manager | Self::FrontDesk),
            Permission::MoneyView
            | Permission::MoneyEdit
            | Permission::MoneyRefund
            | Permission::ReportsView
            | Permission::TeamView
            | Permission::PayView => matches!(self, Self::Manager | Self::Bookkeeper),
            Permission::PayEdit => self == Self::Bookkeeper,
        }
    }

    /// Always for the whole company.
    pub fn is_administrator(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }
}

/// A role someone holds: one of ours, or one the company put together itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldRole {
    Named(Role),
    Custom {
        id: Id<CustomRole>,
        name: String,
        permissions: Vec<Permission>,
    },
}

impl HeldRole {
    pub fn holds(&self, permission: Permission) -> bool {
        match self {
            Self::Named(role) => role.holds(permission),
            // A list from before a permission became one for administrators gives it no longer.
            Self::Custom { permissions, .. } => {
                permissions.contains(&permission) && !permission.is_for_administrators()
            }
        }
    }

    fn is_administrator(&self) -> bool {
        match self {
            Self::Named(role) => role.is_administrator(),
            Self::Custom { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleAt {
    pub role: HeldRole,
    pub at: Scope,
}

impl RoleAt {
    pub fn gives(&self, permission: Permission, scope: &Scope) -> bool {
        self.role.holds(permission) && self.at.covers(scope)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CannotGive {
    /// Only an owner makes or unmakes an owner.
    OnlyOwners,
    /// Owners and admins are so for the whole company.
    WholeCompany,
    /// Nobody gives what they do not have.
    NotHeld,
}

/// Whether someone with these roles may give a role to another, or take it away.
pub fn may_give(own: &[RoleAt], given: &RoleAt) -> Result<(), CannotGive> {
    if given.role.is_administrator() && given.at != Scope::Company {
        return Err(CannotGive::WholeCompany);
    }
    let owner = HeldRole::Named(Role::Owner);
    if given.role == owner && !own.iter().any(|held| held.role == owner) {
        return Err(CannotGive::OnlyOwners);
    }
    let has = |permission| own.iter().any(|held| held.gives(permission, &given.at));
    let all = Permission::ALL.into_iter();
    let mut needed = all.filter(|permission| given.role.holds(*permission));
    if needed.all(has) {
        Ok(())
    } else {
        Err(CannotGive::NotHeld)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(role: Role, at: Scope) -> RoleAt {
        RoleAt {
            role: HeldRole::Named(role),
            at,
        }
    }

    fn own(permissions: &[Permission], at: Scope) -> RoleAt {
        RoleAt {
            role: HeldRole::Custom {
                id: Id::example(1),
                name: "Weekend desk".to_owned(),
                permissions: permissions.to_vec(),
            },
            at,
        }
    }

    #[test]
    fn company_settings_are_for_owners_and_admins_and_people_also_for_the_desk() {
        for (role, company, people) in [
            (Role::Owner, true, true),
            (Role::Admin, true, true),
            (Role::Manager, false, true),
            (Role::FrontDesk, false, true),
            (Role::Instructor, false, false),
            (Role::Bookkeeper, false, false),
            (Role::Marketer, false, false),
        ] {
            assert_eq!(role.holds(Permission::CompanyEdit), company, "{role:?}");
            assert_eq!(role.holds(Permission::RolesEdit), company, "{role:?}");
            assert_eq!(role.holds(Permission::PeopleView), people, "{role:?}");
        }
    }

    #[test]
    fn money_is_not_for_the_desk() {
        let may = |role: &Role| role.holds(Permission::MoneyView);
        let found: Vec<_> = Role::ALL.into_iter().filter(may).collect();
        let expected = [Role::Owner, Role::Admin, Role::Manager, Role::Bookkeeper];
        assert_eq!(found, expected);
    }

    #[test]
    fn a_role_of_the_company_never_holds_what_is_for_administrators() {
        let role = own(&Permission::ALL, Scope::Company).role;
        for permission in Permission::ALL {
            assert_eq!(role.holds(permission), !permission.is_for_administrators());
        }
    }

    #[test]
    fn nobody_gives_more_than_they_have() {
        let here = Scope::Studio(Id::example(1));
        let there = Scope::Studio(Id::example(2));
        let owner = [named(Role::Owner, Scope::Company)];
        let admin = [named(Role::Admin, Scope::Company)];
        let desk = [own(&[Permission::PeopleView], here.clone())];
        let edits = own(&[Permission::PeopleEdit], here.clone());
        for (giver, given, expected) in [
            (&owner[..], named(Role::Owner, Scope::Company), Ok(())),
            (
                &admin[..],
                named(Role::Owner, Scope::Company),
                Err(CannotGive::OnlyOwners),
            ),
            (&admin[..], named(Role::Admin, Scope::Company), Ok(())),
            (
                &owner[..],
                named(Role::Admin, here.clone()),
                Err(CannotGive::WholeCompany),
            ),
            (&admin[..], named(Role::Manager, here.clone()), Ok(())),
            (&desk[..], desk[0].clone(), Ok(())),
            (&desk[..], edits, Err(CannotGive::NotHeld)),
            (
                &desk[..],
                own(&[Permission::PeopleView], there),
                Err(CannotGive::NotHeld),
            ),
            (&[], named(Role::Manager, here), Err(CannotGive::NotHeld)),
        ] {
            assert_eq!(may_give(giver, &given), expected, "{given:?}");
        }
    }
}
