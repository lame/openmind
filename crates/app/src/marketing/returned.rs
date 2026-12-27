//! What an email service tells us by itself of the news and offers it took. Whoever calls one spam
//! gets no more, and neither does an address that does not exist any more.

use openmind_core::consent::Evidence;
use openmind_ports::database::DbFault;
use openmind_ports::messages::{MailNews, Reached};
use openmind_ports::repos::{Ending, Repos, Store};

use crate::action::Ask;
use crate::consents::refuse_at;

/// Below the folder where all services bring their news. No connection has such a name.
pub const RESEND: &str = "resend";
/// The key that shows that it is Amazon comes behind it.
pub const AMAZON: &str = "ses/";

/// Whether the news called by this name are of emails.
pub fn is_of_mail(name: &str) -> bool {
    name == RESEND || name.starts_with(AMAZON)
}

fn take(news: &MailNews, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    match news {
        MailNews::CameBack(Reached { to, at }) => {
            for address in to {
                repos.consents().came_back(address, *at)?;
            }
        }
        MailNews::CalledSpam(Reached { to, at }) => {
            for address in to {
                refuse_at(address, (Evidence::ProviderComplaint, *at), repos, ask)?;
            }
        }
        MailNews::Other => {}
    }
    Ok(())
}

/// The same news again changes nothing, and neither does news from before what someone did since.
pub fn hear(store: &dyn Store, ask: &Ask<'_>, news: &MailNews) -> Result<(), DbFault> {
    store.change(&mut |repos| {
        take(news, repos, ask)?;
        Ok(Ending::Keep)
    })
}
