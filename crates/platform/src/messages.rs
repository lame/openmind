//! [`MessageSender`] over Cloudflare's own email service.

use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::{Either, select};
use openmind_ports::messages::{MarketingMessage, MessageSender, OutgoingMessage};
use openmind_ports::service::{
    FaultKind, NOT_DELIVERED, SafeCode, Service, ServiceFault, Step, Written,
};
use worker::js_sys::{Reflect, Uint8Array};
use worker::wasm_bindgen::JsValue;
use worker::{Delay, EmailAttachment, SendEmail, SendEmailBuilder};

const SEND: Step = Step("cloudflare_email.send");
/// Then it counts as down, so that it does not hold up what is behind it.
const LONGEST: Duration = Duration::from_secs(15);

/// The company's sender. Without a service or an address of its own, nothing can be sent.
pub struct CloudflareEmail {
    pub sender: Option<(SendEmail, String)>,
}

impl std::fmt::Debug for CloudflareEmail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CloudflareEmail(..)")
    }
}

fn fault(kind: FaultKind, code: Option<SafeCode>) -> ServiceFault {
    ServiceFault {
        service: Service::CloudflareEmail,
        step: SEND,
        kind,
        status: None,
        code,
        retry_after: None,
    }
}

/// The codes of <https://developers.cloudflare.com/email-service/api/send-emails/workers-api/>.
/// Without a code we do not know whether the message went out.
fn failed(error: &JsValue) -> Written<()> {
    let code = Reflect::get(error, &"code".into()).ok();
    let code = code.and_then(|code| code.as_string());
    let Some(code) = code.as_deref().and_then(SafeCode::read) else {
        return Written::Maybe(fault(FaultKind::Down, None));
    };
    let kind = match code.as_str() {
        "E_RATE_LIMIT_EXCEEDED" | "E_DAILY_LIMIT_EXCEEDED" => FaultKind::RateLimited,
        "E_SENDER_NOT_VERIFIED" | "E_SENDER_DOMAIN_NOT_AVAILABLE" => FaultKind::SignIn,
        NOT_DELIVERED | "E_INTERNAL_SERVER_ERROR" => FaultKind::Down,
        _ => FaultKind::Refused,
    };
    Written::Not(fault(kind, Some(code)))
}

#[async_trait(?Send)]
impl MessageSender for CloudflareEmail {
    async fn send(&self, message: &OutgoingMessage) -> Written<()> {
        let Some((service, from)) = &self.sender else {
            return Written::Not(fault(FaultKind::SignIn, None));
        };
        let email = SendEmailBuilder::new(from, message.to.as_str(), &message.subject);
        email.set_text(&message.text);
        if let Some(calendar) = &message.calendar {
            // As bytes: the service takes a string for Base64.
            let bytes = Uint8Array::from(calendar.as_bytes());
            let kind = "text/calendar; charset=utf-8";
            let file =
                EmailAttachment::new_attachment_with_typed_array("booking.ics", kind, &bytes);
            email.set_attachments(&[file]);
        }
        let sending = Box::pin(service.send_with_builder(&email));
        match select(sending, Delay::from(LONGEST)).await {
            Either::Left((Ok(_), _)) => Written::Done(()),
            Either::Left((Err(error), _)) => failed(&error),
            Either::Right(_) => Written::Maybe(fault(FaultKind::Down, None)),
        }
    }

    /// Its terms allow only what someone asked for.
    fn takes_marketing(&self) -> bool {
        false
    }

    fn knows_marketing_again(&self) -> bool {
        false
    }

    async fn send_marketing(&self, _message: &MarketingMessage) -> Written<()> {
        Written::Not(fault(FaultKind::SignIn, None))
    }
}
