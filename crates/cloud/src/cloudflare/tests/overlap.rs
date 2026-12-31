use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use futures_util::FutureExt;
use serde_json::json;

use super::{cloudflare, direct_host, instance_of, packages::make_package, release};
use crate::run::Host;

struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let flag = Arc::new(Woken(AtomicBool::new(false)));
    let waker = Waker::from(flag);
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    for _ in 0..100 {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
    panic!("it never finishes");
}

#[test]
fn two_release_uploads_never_overlap() {
    let package = make_package("1.2.3", "v1", &json!({}));
    let (account, fake, entropy) = direct_host(package, None, false);
    let host = cloudflare(&account, &fake, &entropy);
    let one = instance_of("studio-one", 1);
    let two = instance_of("studio-two", 2);
    for instance in [&one, &two] {
        host.ensure_bucket(&instance.bucket)
            .now_or_never()
            .unwrap()
            .unwrap();
    }
    fake.world.borrow_mut().delay_put_script.set(true);
    let version = release("1.2.3");
    let (first, second) = block_on(futures_util::future::join(
        host.put_script(&one, &version),
        host.put_script(&two, &version),
    ));
    assert_eq!(first, Ok(()));
    assert_eq!(second, Ok(()));
    let world = fake.world.borrow();
    assert!(!world.upload_overlapped.get());
    assert_eq!(world.delayed_puts, 2);
    assert!(world.pending_script.is_none());
    assert!(world.scripts.contains_key("studio-one"));
    assert!(world.scripts.contains_key("studio-two"));
}
