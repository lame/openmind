//! Which line of business something belongs to, while a studio changes over one line at a time.

use openmind_core::business::Business;
use openmind_core::id::{Id, Merchant};
use openmind_core::service::ServiceKind;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::services::ServiceRow;

/// The line of a session. An archived service counts as a class, whose line changes over last.
pub fn of_session(session: &SessionRow, repos: &dyn Repos) -> Result<Business, DbFault> {
    if session.private.is_some() {
        return Ok(Business::PrivateSessions);
    }
    if session.course.is_some() {
        return Ok(Business::Workshops);
    }
    let services = repos.services().all()?;
    let service = services.iter().find(|one| one.id == session.service);
    Ok(service.map_or(Business::Classes, |one| Business::of_service(one.kind)))
}

/// The line of what is sold. `None`: it hangs on none, such as a mat.
pub fn of_product(product: &ProductRow, services: &[ServiceRow]) -> Option<Business> {
    let covers = product.coverage.iter().map(|line| {
        if line.appointment_option_id.is_some() {
            return Some(ServiceKind::Appointment);
        }
        let named = line.service_id.as_ref()?;
        let service = services.iter().find(|one| one.id == *named);
        service.map(|one| one.kind)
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
    let services = repos.services().all()?;
    let is_ours = |product: &ProductRow| {
        let line = of_product(product, &services);
        let follows = |one: &MerchantRow| line.is_some_and(|line| one.lines.follows(line));
        !sellers
            .iter()
            .any(|one| one.id == product.merchant && follows(one))
    };
    Ok(products.into_iter().filter(is_ours).collect())
}
