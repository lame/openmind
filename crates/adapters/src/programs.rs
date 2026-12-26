//! Reads the description of a program: a small JSON file at the address that is its name.

use async_trait::async_trait;
use jiff::SignedDuration;
use openmind_core::agent::Program;
use openmind_ports::http::{Method, Request, Url};
use openmind_ports::programs::Programs;
use openmind_ports::service::{Service, ServiceFault, Step};
use serde::Deserialize;

use crate::client::{Outside, Profile, ServiceClient};

const DESCRIBE: Step = Step("program.describe");
const LONGEST_NAME: usize = 80;

#[derive(Clone, Debug)]
pub struct DescribedPrograms(ServiceClient);

/// The parts we use, by the names of RFC 7591.
#[derive(Deserialize)]
struct Description {
    client_id: String,
    client_name: String,
    redirect_uris: Vec<String>,
}

impl DescribedPrograms {
    /// A person waits, and the address is one that a stranger chose. So it gets one short try and
    /// little room.
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            try_deadline: SignedDuration::from_secs(5),
            total_deadline: SignedDuration::from_secs(5),
            tries: 1,
            max_answer_bytes: 20_000,
            ..Profile::of(Service::Program)
        };
        Self(ServiceClient::new(outside, profile))
    }
}

#[async_trait(?Send)]
impl Programs for DescribedPrograms {
    async fn describe(&self, address: Url) -> Result<Program, ServiceFault> {
        let request = Request::new(Method::Get, address);
        let said: Description = self.0.read(DESCRIBE, request).await?;
        let name = said.client_name.trim().chars();
        Ok(Program {
            id: said.client_id,
            name: name
                .filter(|letter| !letter.is_control())
                .take(LONGEST_NAME)
                .collect(),
            returns: said.redirect_uris,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use futures_executor::block_on;
    use jiff::Timestamp;
    use openmind_ports::service::FaultKind;
    use openmind_testkit::ambient::SetClock;
    use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

    use super::*;

    fn describe(reply: Reply) -> Result<Program, FaultKind> {
        let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
        let outside = Outside {
            http: Rc::new(ScriptedHttp::new(Rc::clone(&clock), [reply])),
            clock: Rc::<SetClock>::clone(&clock),
            pause: clock,
            entropy: Rc::new(SameByte(0)),
            watch: Rc::new(Reports::default()),
        };
        let address = Url::parse("https://assistant.example/client.json").unwrap();
        block_on(DescribedPrograms::new(outside).describe(address)).map_err(|fault| fault.kind)
    }

    #[test]
    fn a_program_says_its_name_and_where_it_sends_people() {
        let said = r#"{ "client_id": "https://assistant.example/client.json",
            "client_name": " Helper\u0007 ", "client_uri": "https://assistant.example",
            "redirect_uris": ["https://assistant.example/back"] }"#;
        let program = describe(answer(200, said)).unwrap();
        assert_eq!(program.id, "https://assistant.example/client.json");
        assert_eq!(program.name, "Helper");
        assert_eq!(program.returns, ["https://assistant.example/back"]);
    }

    #[test]
    fn a_page_that_is_no_description_is_no_program() {
        for (status, body) in [(200, "<html>"), (302, ""), (200, r#"{ "client_id": "a" }"#)] {
            assert_eq!(
                describe(answer(status, body)),
                Err(FaultKind::ChangedFormat)
            );
        }
        assert_eq!(describe(answer(404, "")), Err(FaultKind::NotFound));
    }
}
