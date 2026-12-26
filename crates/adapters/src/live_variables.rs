//! Asks the live deployment for the variables of a deployment for tests. The answer never holds one
//! that is live.

use jiff::SignedDuration;
use openmind_core::keys::token;
use openmind_core::secret::Secret;
use openmind_core::variable::{Deployment, Values, Variable};
use openmind_ports::http::{Method, Request, Url};
use openmind_ports::service::{
    FaultKind, IdempotencyKey, Resend, Service, ServiceFault, Step, Written,
};
use serde::{Deserialize, Serialize};

use crate::client::{Outside, Profile, ServiceClient};

const READ: Step = Step("live.read_test_variables");
/// The Worker is bound by name, so no address is looked up. Nobody can own one under `.invalid`.
const ADDRESS: &str = "https://live.invalid/api/v1/variables/for-test";

#[derive(Clone, Debug)]
pub struct LiveVariables {
    client: ServiceClient,
    outside: Outside,
}

#[derive(Serialize)]
struct Asked<'a> {
    key: &'a str,
    deployment: Option<&'a str>,
}

#[derive(Deserialize)]
struct Said {
    values: Vec<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
    value: String,
}

impl LiveVariables {
    /// Whoever opened the test deployment waits, so it gets one short try.
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            try_deadline: SignedDuration::from_secs(5),
            total_deadline: SignedDuration::from_secs(5),
            tries: 1,
            max_answer_bytes: 200_000,
            ..Profile::of(Service::LiveDeployment)
        };
        Self {
            client: ServiceClient::new(outside.clone(), profile),
            outside,
        }
    }

    pub async fn read(
        &self,
        key: &Secret,
        deployment: Option<&Deployment>,
    ) -> Result<Values, ServiceFault> {
        let asked = Asked {
            key: key.reveal(),
            deployment: deployment.map(Deployment::as_str),
        };
        let request = Request::new(Method::Post, Url::fixed(ADDRESS)).json(&asked);
        let request = request.map_err(|_| ServiceFault {
            service: Service::LiveDeployment,
            step: READ,
            kind: FaultKind::Refused,
            status: None,
            code: None,
            retry_after: None,
        })?;
        let mut random = [0; 32];
        self.outside.entropy.fill(&mut random);
        let once = IdempotencyKey(token(random).reveal().to_owned());
        let said: Written<Said> = self
            .client
            .write(READ, request, Resend::WithKey(once))
            .await;
        match said {
            // One that only a newer live release knows is of no use here.
            Written::Done(said) => Ok(said
                .values
                .into_iter()
                .filter_map(|one| Some((Variable::named(&one.name)?, Secret::new(one.value))))
                .collect()),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use futures_executor::block_on;
    use jiff::Timestamp;
    use openmind_testkit::ambient::SetClock;
    use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

    use super::*;

    fn asked(reply: Reply) -> (Rc<ScriptedHttp>, Result<Values, FaultKind>) {
        let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
        let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), [reply]));
        let live = LiveVariables::new(Outside {
            http: Rc::<ScriptedHttp>::clone(&http),
            clock: Rc::<SetClock>::clone(&clock),
            pause: clock,
            entropy: Rc::new(SameByte(0)),
            watch: Rc::new(Reports::default()),
        });
        let key = Secret::new("the-key".to_owned());
        let name = "pr-12".parse().ok();
        let said = block_on(live.read(&key, name.as_ref()));
        (http, said.map_err(|fault| fault.kind))
    }

    #[test]
    fn the_live_one_is_asked_with_the_key_and_the_name() {
        let said = r#"{ "values": [{ "name": "EMAIL_FROM", "value": "a@example.com" },
            { "name": "FROM_THE_FUTURE", "value": "x" }] }"#;
        let (http, values) = asked(answer(200, said));
        let values = values.unwrap();
        assert_eq!(values.iter().count(), 1);
        let address = values.get(Variable::EmailFrom).unwrap();
        assert_eq!(address.reveal(), "a@example.com");
        let (request, _) = http.sent().remove(0);
        let body = request.body.unwrap().bytes;
        assert_eq!(body, br#"{"key":"the-key","deployment":"pr-12"}"#);
        assert_eq!(request.url.as_str(), ADDRESS);
    }

    #[test]
    fn a_no_and_silence_are_not_an_empty_answer() {
        for (reply, kind) in [
            (answer(403, "{}"), FaultKind::SignIn),
            (answer(503, ""), FaultKind::Down),
            (answer(200, "{}"), FaultKind::ChangedFormat),
        ] {
            let (http, said) = asked(reply);
            assert_eq!(said, Err(kind));
            assert_eq!(http.sent().len(), 1);
        }
    }
}
