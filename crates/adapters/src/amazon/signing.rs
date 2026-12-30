//! How each request to Amazon is signed: "Signature Version 4". The secret itself never travels.

use jiff::Timestamp;
use openmind_core::keys::hex;
use openmind_core::secret::Secret;
use openmind_core::signed::{digest_hex, sign_in_turn};
use openmind_ports::http::{HeaderText, Request};

use super::AmazonAccount;

const HOW: &str = "AWS4-HMAC-SHA256";
const SERVICE: &str = "ses";
const END: &str = "aws4_request";
/// The headers that are signed, in the order of the alphabet.
const SIGNED: &str = "content-type;host;x-amz-date";

/// For a `POST` without anything behind the path. `None` for one without a body.
pub fn sign(
    request: Request,
    (host, path): (&str, &str),
    account: &AmazonAccount,
    now: Timestamp,
) -> Option<Request> {
    let body = request.body.as_ref()?;
    let (kind, digest) = (body.content_type.as_ref(), digest_hex(&body.bytes));
    let at = now.strftime("%Y%m%dT%H%M%SZ").to_string();
    let day = now.strftime("%Y%m%d").to_string();
    let asked = format!(
        "POST\n{path}\n\ncontent-type:{kind}\nhost:{host}\nx-amz-date:{at}\n\n{SIGNED}\n{digest}"
    );
    let region = account.region.as_str();
    let scope = format!("{day}/{region}/{SERVICE}/{END}");
    let text = format!("{HOW}\n{at}\n{scope}\n{}", digest_hex(asked.as_bytes()));
    let start = Secret::new(format!("AWS4{}", account.key.reveal()));
    let signature = sign_in_turn(&start, &[&day, region, SERVICE, END, &text])?;
    let (id, signature) = (account.key_id.reveal(), hex(&signature));
    let shown = Secret::new(format!(
        "{HOW} Credential={id}/{scope}, SignedHeaders={SIGNED}, Signature={signature}"
    ));
    let request = request
        .header("x-amz-date", HeaderText::Plain(at))
        .header("authorization", HeaderText::Secret(shown));
    Some(request)
}
