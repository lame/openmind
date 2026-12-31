//! What the browser is told with the page of the payment box.

use openmind_ports::database::DbFault;
use openmind_ports::repos::Store;

pub const PAGE: &str = "/pay/box";

/// Apple Pay and Google Pay are asked for by Stripe's own frame in ours.
pub const PERMISSIONS: &str = "camera=(), microphone=(), geolocation=(), payment=(self \"https://js.stripe.com\" \"https://*.js.stripe.com\")";

/// The rules of the page, as `Content-Security-Policy`. Those under `/pay/` in `web/public/_headers`
/// are for the hosted pages, which show no check for robots. Here each website on which people may
/// pay is named too. The server can't see the ticket when it sends the page, so the box itself asks
/// which one it is.
pub fn content_policy(store: &dyn Store) -> Result<String, DbFault> {
    let mut framed_by = Vec::new();
    store.look(&mut |repos| {
        let sites = repos.sites().list()?.into_iter();
        framed_by = sites
            .filter(|site| site.allows.payment)
            .flat_map(|site| site.origins)
            .map(|origin| origin.as_str().to_owned())
            .collect();
        Ok(())
    })?;
    let framed_by = if framed_by.is_empty() {
        "'none'".to_owned()
    } else {
        framed_by.join(" ")
    };
    let turnstile = "https://challenges.cloudflare.com";
    Ok(format!(
        "default-src 'none'; \
         script-src 'self' https://js.stripe.com https://*.js.stripe.com {turnstile}; \
         frame-src https://js.stripe.com https://*.js.stripe.com https://hooks.stripe.com {turnstile}; \
         style-src 'self'; img-src 'self'; font-src 'self'; \
         connect-src 'self' https://api.stripe.com; \
         base-uri 'none'; form-action 'self'; frame-ancestors {framed_by}"
    ))
}
