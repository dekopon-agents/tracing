#![cfg(feature = "std")]

use std::thread;
use tracing::subscriber::with_default;
use tracing_mock::{expect, subscriber};

// Registering a `Dispatch` visits the callsites that exist when the visit
// begins, while holding the dispatcher registry's lock. A callsite that another
// thread hits for the first time during that visit is not part of it, so the
// interest which that thread computes is the one that stays cached.
//
// The thread can't read the registry, because it is locked. If it asks its own
// default dispatcher instead, and it has none, `NoSubscriber` answers
// `Interest::never()`, and the subscriber being registered never sees the
// callsite.
//
// This test needs its own binary: with any other live `Dispatch` in the process
// `has_just_one` is false, and the new thread waits for the registry's lock
// while the registration waits for the thread.
#[test]
fn subscriber_observes_callsite_first_hit_while_it_was_being_registered() {
    fn earlier() {
        tracing::info!(target: "earlier", "earlier callsite");
    }

    fn emit() {
        tracing::info!("shared callsite");
    }

    // An earlier subscriber leaves behind a callsite for the next registration
    // to visit, and a max level that lets other threads reach `emit`'s callsite.
    with_default(subscriber::mock().run(), earlier);

    let (subscriber, handle) = subscriber::mock()
        .with_filter(|meta| {
            // The visit has begun. No default is set on the new thread, so its
            // event is correctly dropped -- but it also registers the callsite
            // and caches its interest.
            if meta.target() == "earlier" {
                thread::spawn(emit).join().unwrap();
            }
            true
        })
        .event(expect::event().with_fields(expect::msg("shared callsite")))
        .only()
        .run_with_handle();

    with_default(subscriber, emit);

    handle.assert_finished();
}
