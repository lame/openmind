//! A computer at the front desk that stays ready: who may stand at it, for how long, and how often
//! someone may try a PIN. The computer is one factor, and the PIN is the other. Both together open
//! the work at the desk of one studio, and nothing else.

use std::str::FromStr;

use jiff::SignedDuration;

use crate::access::{HeldRole, Permission, Role, RoleAt, Scope};
use crate::id::{Id, Studio};
use crate::looks::OtherForm;
use crate::secret::Secret;

/// Before its name in the cookie, so that a turn at the desk is never taken for a usual sign-in.
pub const TURN: &str = "omd.";
/// Since someone last came in there.
pub const UNUSED_FOR: SignedDuration = SignedDuration::from_hours(90 * 24);
/// A browser keeps nothing for longer.
pub const COMPUTER_LASTS: SignedDuration = SignedDuration::from_hours(400 * 24);
/// However busy the desk is.
pub const TURN_LASTS: SignedDuration = SignedDuration::from_hours(12);
/// Wrong PINs on one computer within [`TRIES_WITHIN`] that shut it until someone opens it.
pub const COMPUTER_TRIES: u32 = 20;
pub const TRIES_WITHIN: SignedDuration = SignedDuration::from_hours(1);
/// Wrong PINs in a row for one person before they have to wait.
const TRIES_BEFORE_A_WAIT: u32 = 5;
const FIRST_WAIT: u32 = 5;
const LONGEST_WAIT: u32 = 60;
const DIGITS: usize = 6;

/// How long after so many wrong PINs in a row the next one counts. It doubles up to an hour.
pub fn wait_after(wrong: u32) -> Option<SignedDuration> {
    let more = wrong.checked_sub(TRIES_BEFORE_A_WAIT)?;
    let minutes = 2_u32.saturating_pow(more).saturating_mul(FIRST_WAIT);
    Some(SignedDuration::from_mins(minutes.min(LONGEST_WAIT).into()))
}

/// Six digits that someone types at the desk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeskPin(Secret);

impl DeskPin {
    pub fn secret(&self) -> &Secret {
        &self.0
    }

    /// Among the first that anyone would try: one or two digits over and over, or a row.
    pub fn is_easy(&self) -> bool {
        let digits = self.0.reveal().as_bytes();
        let repeats = |length: usize| {
            digits
                .iter()
                .zip(digits.iter().skip(length))
                .all(|(a, b)| a == b)
        };
        let steps = |step: i16| {
            let mut pairs = digits.iter().zip(digits.iter().skip(1));
            pairs.all(|(a, b)| i16::from(*b).checked_sub(i16::from(*a)) == Some(step))
        };
        repeats(1) || repeats(2) || repeats(3) || steps(1) || steps(-1)
    }
}

impl FromStr for DeskPin {
    type Err = OtherForm;

    fn from_str(text: &str) -> Result<Self, OtherForm> {
        let is_pin = text.len() == DIGITS && text.bytes().all(|byte| byte.is_ascii_digit());
        is_pin
            .then(|| Self(Secret::new(text.to_owned())))
            .ok_or(OtherForm)
    }
}

/// What of these roles counts at the desk of a studio: no more than the front desk may do there.
/// Empty for whoever does not book for clients there, because they have nothing to do at it.
pub fn desk_roles(roles: &[RoleAt], studio: &Id<Studio>) -> Vec<RoleAt> {
    let here = Scope::Studio(studio.clone());
    let works_there = roles
        .iter()
        .any(|held| held.gives(Permission::BookingsEdit, &here));
    if !works_there {
        return Vec::new();
    }
    let all = roles.iter().filter(|held| held.at.covers(&here));
    let at_desk = all.filter_map(|held| narrowed(&held.role));
    at_desk
        .map(|role| RoleAt {
            role,
            at: here.clone(),
        })
        .collect()
}

fn narrowed(role: &HeldRole) -> Option<HeldRole> {
    let at_desk = |permission: &Permission| Role::FrontDesk.holds(*permission);
    match role {
        HeldRole::Named(named) => {
            let holds_all = Permission::ALL
                .iter()
                .filter(|one| at_desk(one))
                .all(|one| named.holds(*one));
            holds_all.then_some(HeldRole::Named(Role::FrontDesk))
        }
        HeldRole::Custom {
            id,
            name,
            permissions,
        } => Some(HeldRole::Custom {
            id: id.clone(),
            name: name.clone(),
            permissions: permissions.iter().copied().filter(at_desk).collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(text: &str) -> DeskPin {
        text.parse().unwrap()
    }

    #[test]
    fn a_pin_is_six_digits() {
        for wrong in ["", "12345", "1234567", "12345a", "12 456", "１２３４５６"] {
            assert!(wrong.parse::<DeskPin>().is_err(), "{wrong}");
        }
        assert_eq!(pin("204918").secret().reveal(), "204918");
        assert_eq!(format!("{:?}", pin("204918")), "DeskPin(Secret(..))");
    }

    #[test]
    fn what_anyone_tries_first_is_easy() {
        for easy in ["000000", "121212", "123123", "123456", "987654", "456789"] {
            assert!(pin(easy).is_easy(), "{easy}");
        }
        for good in ["204918", "112233", "123457", "901234"] {
            assert!(!pin(good).is_easy(), "{good}");
        }
    }

    #[test]
    fn whoever_goes_on_trying_waits_longer() {
        let waits = [4, 5, 6, 7, 8, 9, 40].map(wait_after);
        let minutes = waits.map(|wait| wait.map(|wait| wait.as_mins()));
        let expected = [
            None,
            Some(5),
            Some(10),
            Some(20),
            Some(40),
            Some(60),
            Some(60),
        ];
        assert_eq!(minutes, expected);
    }

    fn named(role: Role, at: Scope) -> RoleAt {
        RoleAt {
            role: HeldRole::Named(role),
            at,
        }
    }

    #[test]
    fn nobody_has_more_at_the_desk_than_the_front_desk_and_only_at_that_studio() {
        let here = Id::example(1);
        let at = |number| Scope::Studio(Id::example(number));
        let desk = vec![named(Role::FrontDesk, at(1))];
        for role in [Role::Owner, Role::Admin, Role::Manager, Role::FrontDesk] {
            assert_eq!(desk_roles(&[named(role, Scope::Company)], &here), desk);
        }
        assert_eq!(desk_roles(&[named(Role::Manager, at(2))], &here), []);
        for role in [Role::Instructor, Role::Bookkeeper, Role::Marketer] {
            assert_eq!(desk_roles(&[named(role, Scope::Company)], &here), []);
        }
    }

    #[test]
    fn a_role_of_the_company_keeps_only_what_is_work_at_the_desk() {
        let custom = |permissions: &[Permission]| HeldRole::Custom {
            id: Id::example(1),
            name: "Weekend desk".to_owned(),
            permissions: permissions.to_vec(),
        };
        let held = |permissions: &[Permission]| {
            let role = custom(permissions);
            desk_roles(
                &[RoleAt {
                    role,
                    at: Scope::Company,
                }],
                &Id::example(1),
            )
        };
        let found = held(&[Permission::BookingsEdit, Permission::MoneyRefund]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].role, custom(&[Permission::BookingsEdit]));
        assert_eq!(held(&[Permission::PeopleView, Permission::MoneyRefund]), []);
    }
}
