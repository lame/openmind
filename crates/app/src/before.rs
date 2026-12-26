//! What an action needs to know from elsewhere. It is asked before the change begins, because a
//! transaction waits for nothing.

use openmind_contract::agents::{AllowAgent, GetAccessAsked};
use openmind_contract::outside::FinishOutsideSignIn;
use openmind_ports::outside_sign_in::OutsideSignIn;
use openmind_ports::programs::Programs;
use openmind_ports::repos::Store;

use crate::action::{Ask, Command, Query, Said};
use crate::actions::{Failed, Input};
use crate::agents::describe;
use crate::run::{failed, read};
use crate::sign_in::identify;

#[derive(Clone, Copy)]
pub struct Services<'a> {
    pub sign_in: &'a dyn OutsideSignIn,
    pub programs: &'a dyn Programs,
}

impl std::fmt::Debug for Services<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Services")
    }
}

/// The answer goes into [`Ask::outside`]. `None` for most actions, which need nothing.
pub async fn before(
    services: Services<'_>,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Failed> {
    let said = if path == FinishOutsideSignIn::FACTS.path {
        let identity = identify(services.sign_in, store, ask, input).await;
        identity.map(|identity| Some(Said::Identity(identity)))
    } else if path == GetAccessAsked::FACTS.path {
        match read(Input::Pairs(input)) {
            Ok(asked) => describe(services.programs, &asked, ask).await,
            Err(code) => Err(code.into()),
        }
    } else if path == AllowAgent::FACTS.path {
        match read::<AllowAgent>(Input::Json(input)) {
            Ok(allow) => describe(services.programs, &allow.asked, ask).await,
            Err(code) => Err(code.into()),
        }
    } else {
        Ok(None)
    };
    said.map_err(|stop| failed(stop, ask))
}
