//! How each request to Amazon is signed: "Signature Version 4". The secret itself never travels.

use jiff::Timestamp;
use openmind_core::keys::hex;
use openmind_core::secret::Secret;
use openmind_core::signed::{digest_hex, sign_in_turn};
use openmind_ports::http::{HeaderText, Method, Request};

const HOW: &str = "AWS4-HMAC-SHA256";
const END: &str = "aws4_request";

/// Who signs, and for which of Amazon's services.
#[derive(Clone, Copy, Debug)]
pub struct Signer<'a> {
    pub key_id: &'a Secret,
    pub key: &'a Secret,
    /// Such as `us-east-1`.
    pub region: &'a str,
    /// Such as `ses`.
    pub service: &'static str,
}

fn word(method: Method) -> &'static str {
    match method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Patch => "PATCH",
        Method::Delete => "DELETE",
    }
}

impl Signer<'_> {
    /// Signs the address, the body and every header. What stands behind a `?` has to be in the order
    /// of the alphabet. `None` if the address has no host or a header is a secret.
    pub fn sign(self, request: Request, now: Timestamp) -> Option<Request> {
        let at = now.strftime("%Y%m%dT%H%M%SZ").to_string();
        let day = now.strftime("%Y%m%d").to_string();
        let request = request.header("x-amz-date", HeaderText::Plain(at.clone()));
        let (_, address) = request.url.as_str().split_once("://")?;
        let (address, query) = address.split_once('?').unwrap_or((address, ""));
        let (host, path) = address.split_once('/')?;

        let mut headers = vec![("host", host)];
        if let Some(body) = &request.body {
            headers.push(("content-type", body.content_type.as_ref()));
        }
        for (name, text) in &request.headers {
            match text {
                HeaderText::Plain(text) => headers.push((name, text)),
                HeaderText::Secret(_) => return None,
            }
        }
        headers.sort_unstable();
        let names: Vec<_> = headers.iter().map(|(name, _)| *name).collect();
        let signed = names.join(";");
        let lines = headers.iter().fold(String::new(), |lines, (name, text)| {
            lines + name + ":" + text + "\n"
        });
        let body = request.body.as_ref().map(|body| body.bytes.as_slice());
        let digest = digest_hex(body.unwrap_or_default());
        let method = word(request.method);
        let asked = format!("{method}\n/{path}\n{query}\n{lines}\n{signed}\n{digest}");

        let Self {
            region, service, ..
        } = self;
        let scope = format!("{day}/{region}/{service}/{END}");
        let text = format!("{HOW}\n{at}\n{scope}\n{}", digest_hex(asked.as_bytes()));
        let start = Secret::new(format!("AWS4{}", self.key.reveal()));
        let signature = sign_in_turn(&start, &[&day, region, service, END, &text])?;
        let (id, signature) = (self.key_id.reveal(), hex(&signature));
        let shown = Secret::new(format!(
            "{HOW} Credential={id}/{scope}, SignedHeaders={signed}, Signature={signature}"
        ));
        Some(request.header("authorization", HeaderText::Secret(shown)))
    }
}
