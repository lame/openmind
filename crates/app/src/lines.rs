//! Which line of business something belongs to, while a studio changes over one line at a time.

use openmind_core::business::Business;
use openmind_core::id::{Id, Merchant, Service};
use openmind_core::service::ServiceKind;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::schedule::SessionRow;

/// The line of a session, also when its service was archived since.
pub fn of_session(session: &SessionRow, repos: &dyn Repos) -> Result<Business, DbFault> {
    if session.private.is_some() || session.course.is_some() {
        return Ok(of_session_among(session, &[]));
    }
    Ok(of_session_among(session, &repos.services().kinds()?))
}

/// The same for many sessions, with the services read once.
pub fn of_session_among(session: &SessionRow, kinds: &[(Id<Service>, ServiceKind)]) -> Business {
    if session.private.is_some() {
        return Business::PrivateSessions;
    }
    if session.course.is_some() {
        return Business::Workshops;
    }
    of_service(&session.service, kinds)
}

/// The line of the classes of a service.
pub fn of_service(service: &Id<Service>, kinds: &[(Id<Service>, ServiceKind)]) -> Business {
    let known = kinds.iter().find(|(id, _)| id == service);
    known.map_or(Business::Classes, |(_, kind)| Business::of_service(*kind))
}

/// The line of what is sold. `None`: it hangs on none, such as a mat.
pub fn of_product(product: &ProductRow, kinds: &[(Id<Service>, ServiceKind)]) -> Option<Business> {
    let covers = product.coverage.iter().map(|line| {
        if line.appointment_option_id.is_some() {
            return Some(ServiceKind::Appointment);
        }
        let named = line.service_id.as_ref()?;
        let known = kinds.iter().find(|(id, _)| id == named);
        known.map(|(_, kind)| *kind)
    });
    Business::of_product(product.terms.kind(), &covers.collect::<Vec<_>>())
}

/// Whether the old system still keeps this line for the merchant.
pub fn follows(
    line: Business,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let sellers = repos.books().merchants()?;
    let mut sellers = sellers.iter();
    Ok(sellers.any(|one| one.id == *merchant && one.lines.follows(line)))
}

/// Without what belongs to a line that still follows the old system: it is sold there.
pub fn only_ours(
    products: Vec<ProductRow>,
    sellers: &[MerchantRow],
    repos: &dyn Repos,
) -> Result<Vec<ProductRow>, DbFault> {
    if !sellers.iter().any(|one| one.lines.follow_any()) {
        return Ok(products);
    }
    let kinds = repos.services().kinds()?;
    let is_ours = |product: &ProductRow| {
        let line = of_product(product, &kinds);
        let follows = |one: &MerchantRow| line.is_some_and(|line| one.lines.follows(line));
        !sellers
            .iter()
            .any(|one| one.id == product.merchant && follows(one))
    };
    Ok(products.into_iter().filter(is_ours).collect())
}
