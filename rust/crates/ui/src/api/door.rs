//! Where requests wait while the server wants to know the password.
//!
//! A sign-in runs out after a while, and when the password changes. Whatever the server refuses then waits here until
//! somebody has signed in, and is sent again. So nobody who asks for something has to know about it, and nothing that
//! was about to be saved is lost.

use leptos::prelude::*;
use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    task::{Poll, Waker},
};

thread_local! {
    static DOOR: Door = Door::new();
}

struct Door {
    is_closed: ArcRwSignal<bool>,
    /// Counts how often somebody has signed in.
    opened: Cell<u32>,
    waiting: RefCell<Vec<Waker>>,
}

impl Door {
    fn new() -> Self {
        Self { is_closed: ArcRwSignal::new(false), opened: Cell::new(0), waiting: RefCell::default() }
    }
}

/// Whether the sign-in page has to be there.
pub fn needs_password() -> bool {
    DOOR.with(|door| door.is_closed.clone()).get()
}

pub(super) fn times_opened() -> u32 {
    DOOR.with(|door| door.opened.get())
}

/// Somebody has signed in. Everybody who waits may try again, in the order in which they came.
pub(super) fn open() {
    let (is_closed, waiting) = DOOR.with(|door| {
        door.opened.set(door.opened.get() + 1);
        (door.is_closed.clone(), door.waiting.take())
    });
    is_closed.set(false);
    waiting.into_iter().for_each(Waker::wake);
}

/// The server has refused a request that was sent when the door had been opened this many times. Returns when it is
/// worth another try.
pub(super) async fn refused(sent: u32) {
    // Somebody may have signed in while the answer was on its way.
    if times_opened() != sent {
        return;
    }
    DOOR.with(|door| door.is_closed.clone()).set(true);
    poll_fn(|context| {
        if times_opened() != sent {
            return Poll::Ready(());
        }
        DOOR.with(|door| door.waiting.borrow_mut().push(context.waker().clone()));
        Poll::Pending
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt;

    #[test]
    fn what_was_refused_waits_until_somebody_has_signed_in() {
        assert!(!untrack(needs_password));
        let sent = times_opened();
        let mut saving = Box::pin(refused(sent));
        assert!(saving.as_mut().now_or_never().is_none());
        assert!(untrack(needs_password), "the sign-in page is there");

        open();
        assert!(!untrack(needs_password));
        assert!(saving.now_or_never().is_some());
    }

    #[test]
    fn a_late_answer_does_not_ask_for_the_password_again() {
        let sent = times_opened();
        assert!(refused(sent).now_or_never().is_none());
        open();
        assert!(refused(sent).now_or_never().is_some(), "it was sent before that");
        assert!(!untrack(needs_password));
        assert!(refused(times_opened()).now_or_never().is_none(), "this one was sent afterwards");
        assert!(untrack(needs_password));
        open();
    }
}
