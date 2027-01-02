//! Files that nobody can read from the bucket alone: each part is sealed with a key of the instance.
//! So are the files of an import, which are the whole list of a studio's clients, and scanned forms.

use std::cell::Cell;

use async_trait::async_trait;
use openmind_core::keys::Purpose;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};

use crate::action::Ask;

pub(crate) struct Sealed<'a> {
    pub files: &'a dyn Files,
    pub ask: &'a Ask<'a>,
    pub purpose: Purpose,
    /// A part was there and did not open. Trying again would not help.
    pub broken: Cell<bool>,
}

impl<'a> Sealed<'a> {
    pub fn new(files: &'a dyn Files, ask: &'a Ask<'a>, purpose: Purpose) -> Self {
        Self {
            files,
            ask,
            purpose,
            broken: Cell::new(false),
        }
    }
}

fn fault(step: &'static str) -> ServiceFault {
    ServiceFault {
        service: Service::Files,
        step: Step(step),
        kind: FaultKind::ChangedFormat,
        status: None,
        code: None,
        retry_after: None,
    }
}

/// A part opens only in its own place.
fn about(part: &FilePart) -> String {
    format!("{}/{}", part.file, part.number)
}

#[async_trait(?Send)]
impl Files for Sealed<'_> {
    async fn put(&self, part: &FilePart, bytes: Vec<u8>) -> Written<()> {
        let root = &self.ask.secrets.root;
        let nonce = self.ask.random();
        match root.seal_bytes(self.purpose, &about(part), &bytes, nonce) {
            Ok(sealed) => self.files.put(part, sealed).await,
            Err(_) => Written::Not(fault("files.seal")),
        }
    }

    async fn get(&self, part: &FilePart) -> Result<Option<Vec<u8>>, ServiceFault> {
        let Some(sealed) = self.files.get(part).await? else {
            return Ok(None);
        };
        let root = &self.ask.secrets.root;
        let plain = root.open_bytes(self.purpose, &about(part), &sealed);
        self.broken.set(self.broken.get() || plain.is_err());
        plain.map(Some).map_err(|_| fault("files.open"))
    }

    async fn delete(&self, part: &FilePart) -> Written<()> {
        self.files.delete(part).await
    }
}
