//! Google Drive, only with a folder and files that we made.
//!
//! Written from the types of Google's own library for Node, `@googleapis/drive`. Not tried against
//! Google itself yet: docs/design/13-open-points.md.

use async_trait::async_trait;
use openmind_core::secret::Secret;
use openmind_ports::http::{Body, Method, Url};
use openmind_ports::linked::{Folder, OurFolder, Put};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::{api_kind, changed, profile, reason, request};
use crate::client::{Outside, Profile, ServiceClient};

const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const FOLDER: &str = "application/vnd.google-apps.folder";
const TABLE: &str = "text/csv";

const NEW_ID: Step = Step("google_drive.new_id");
const MAKE: Step = Step("google_drive.make_folder");
const LOOK: Step = Step("google_drive.find_folder");
const ADD: Step = Step("google_drive.add_file");
const FILL: Step = Step("google_drive.fill_file");

#[derive(Clone, Debug)]
pub struct GoogleDrive(ServiceClient);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct New<'a> {
    id: &'a str,
    name: &'a str,
    mime_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parents: Option<[&'a str; 1]>,
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<String>,
}

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    trashed: bool,
}

/// People may move what we made to a shared drive. Unasked, Google says that it is not there.
fn shared(url: Url) -> Url {
    url.query("supportsAllDrives", "true")
}

/// That what we write in is gone is an answer too.
fn put(written: Written<IgnoredAny>) -> Written<Put> {
    match written {
        Written::Done(_) => Written::Done(Put::Done),
        Written::Maybe(fault) | Written::Not(fault) if fault.kind == FaultKind::NotFound => {
            Written::Done(Put::PlaceGone)
        }
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }
}

impl GoogleDrive {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            read_kind: api_kind,
            read_code: reason,
            ..profile(Service::GoogleDrive)
        };
        Self(ServiceClient::new(outside, profile))
    }

    async fn create(&self, step: Step, access: &Secret, new: &New<'_>) -> Written<Put> {
        let url = shared(Url::fixed(FILES).query("fields", "id"));
        let Ok(request) = request(Method::Post, url, access).json(new) else {
            return Written::Not(changed(Service::GoogleDrive, step));
        };
        // It has an id of ours, so sending it twice makes one.
        match put(self.0.write(step, request, Resend::SameResult).await) {
            // It is there already.
            Written::Maybe(fault) | Written::Not(fault) if fault.status == Some(409) => {
                Written::Done(Put::Done)
            }
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
            Written::Done(put) => Written::Done(put),
        }
    }
}

#[async_trait(?Send)]
impl Folder for GoogleDrive {
    async fn make(&self, access: &Secret, name: &str) -> Written<String> {
        let id = match self.new_id(access).await {
            Ok(id) => id,
            Err(fault) => return Written::Not(fault),
        };
        let new = New {
            id: &id,
            name,
            mime_type: FOLDER,
            parents: None,
        };
        match self.create(MAKE, access, &new).await {
            Written::Done(Put::Done) => Written::Done(id),
            Written::Done(Put::PlaceGone) => Written::Not(changed(Service::GoogleDrive, MAKE)),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }

    async fn is_there(&self, folder: OurFolder<'_>) -> Result<bool, ServiceFault> {
        let url = Url::fixed(FILES).step(folder.id).query("fields", "trashed");
        let url = shared(url);
        let ask = request(Method::Get, url, folder.access);
        match self.0.read::<Found>(LOOK, ask).await {
            Ok(found) => Ok(!found.trashed),
            Err(fault) if fault.kind == FaultKind::NotFound => Ok(false),
            Err(fault) => Err(fault),
        }
    }

    async fn new_id(&self, access: &Secret) -> Result<String, ServiceFault> {
        let url = Url::fixed(FILES).step("generateIds").query("count", "1");
        let ask = request(Method::Get, url, access);
        let made: Ids = self.0.read(NEW_ID, ask).await?;
        let id = made.ids.into_iter().next();
        id.ok_or_else(|| changed(Service::GoogleDrive, NEW_ID))
    }

    async fn add(&self, folder: OurFolder<'_>, file: &str, name: &str) -> Written<Put> {
        let new = New {
            id: file,
            name,
            mime_type: TABLE,
            parents: Some([folder.id]),
        };
        self.create(ADD, folder.access, &new).await
    }

    async fn fill(&self, access: &Secret, file: &str, table: &str) -> Written<Put> {
        let url = Url::fixed(UPLOAD).step(file).query("uploadType", "media");
        let mut request = request(Method::Patch, shared(url.query("fields", "id")), access);
        request.body = Some(Body {
            content_type: TABLE.into(),
            bytes: table.as_bytes().to_vec(),
        });
        put(self.0.write(FILL, request, Resend::SameResult).await)
    }
}
