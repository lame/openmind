//! What the installer gave this instance, and the one place that builds the outside world.

use openmind_app::action::Secrets;
use openmind_core::keys::RootKey;
use openmind_core::secret::Secret;
use openmind_platform::messages::CloudflareEmail;
use worker::Env;

/// `None` without a good root key: nothing may be signed or sealed with a weak one.
pub fn secrets(env: &Env) -> Option<Secrets> {
    let secret = |name| env.secret(name).ok().map(|secret| secret.to_string());
    Some(Secrets {
        root: RootKey::read(&secret("ROOT_SECRET")?).ok()?,
        set_up_code: secret("SETUP_CODE").map(Secret::new),
    })
}

pub fn messages(env: &Env) -> CloudflareEmail {
    let service = env.send_email("EMAIL").ok();
    let from = env.var("EMAIL_FROM").ok().map(|from| from.to_string());
    CloudflareEmail {
        sender: service.zip(from.filter(|from| !from.is_empty())),
    }
}
