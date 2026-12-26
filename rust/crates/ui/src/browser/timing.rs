use leptos::{
    leptos_dom::helpers::TimeoutHandle,
    prelude::*,
    task::{spawn_local, tick},
};
use std::time::Duration;

/// Whoever writes without a pause has everything saved this often, so that a crash takes next to nothing.
const SAVED_AFTER: Duration = Duration::from_secs(2);

/// Runs an action once things have been quiet for a while.
#[derive(Clone, Copy)]
pub struct Debounce {
    delay: Duration,
    waiting: StoredValue<Option<TimeoutHandle>>,
    /// How long it may take at most, however little quiet there is.
    limit: Option<Duration>,
    /// When the first action was put off, in milliseconds.
    since: StoredValue<Option<f64>>,
}

impl Debounce {
    pub fn new(milliseconds: u64) -> Self {
        Self::with(milliseconds, None)
    }

    /// For what must not get lost.
    pub fn saving(milliseconds: u64) -> Self {
        Self::with(milliseconds, Some(SAVED_AFTER))
    }

    fn with(milliseconds: u64, limit: Option<Duration>) -> Self {
        let delay = Duration::from_millis(milliseconds);
        let debounce = Self { delay, waiting: StoredValue::new(None), limit, since: StoredValue::new(None) };
        on_cleanup(move || debounce.cancel());
        debounce
    }

    pub fn run(self, action: impl FnOnce() + 'static) {
        self.run_after(self.delay, action);
    }

    /// The same with a pause of its own.
    pub fn run_after(self, delay: Duration, action: impl FnOnce() + 'static) {
        let since = self.since.try_get_value().flatten();
        self.cancel();
        let delay = self.limit.map_or(delay, |limit| {
            let now = js_sys::Date::now();
            let since = since.unwrap_or(now);
            self.since.try_set_value(Some(since));
            pause_within(delay, limit, now - since)
        });
        let act = move || {
            self.waiting.try_set_value(None);
            self.since.try_set_value(None);
            action();
        };
        self.waiting.try_set_value(set_timeout_with_handle(act, delay).ok());
    }

    pub fn is_waiting(self) -> bool {
        self.waiting.try_with_value(Option::is_some).unwrap_or(false)
    }

    pub fn cancel(self) {
        if let Some(Some(handle)) = self.waiting.try_update_value(Option::take) {
            handle.clear();
        }
        self.since.try_set_value(None);
    }
}

/// How long to wait for quiet, if that began `waited` milliseconds ago and may take no longer than `limit`.
fn pause_within(delay: Duration, limit: Duration, waited: f64) -> Duration {
    delay.min(limit.saturating_sub(Duration::from_millis(waited.max(0.0) as u64)))
}

/// Runs an action when the browser has painted what there is now and a while has passed since then. On a slow computer
/// the time alone says nothing: a single picture may take longer.
#[derive(Clone, Copy)]
pub struct Painted {
    pause: Debounce,
    /// Counts what was asked for, so that only the last action runs.
    turn: StoredValue<u32>,
}

impl Painted {
    pub fn new(milliseconds: u64) -> Self {
        Self { pause: Debounce::new(milliseconds), turn: StoredValue::new(0) }
    }

    pub fn run(self, action: impl FnOnce() + 'static) {
        self.cancel();
        let turn = self.turn.try_get_value();
        after_frames(3, move || {
            if turn.is_some() && self.turn.try_get_value() == turn {
                self.pause.run(action);
            }
        });
    }

    pub fn cancel(self) {
        self.turn.try_update_value(|turn| *turn = turn.wrapping_add(1));
        self.pause.cancel();
    }
}

/// Nothing happens in a hidden window until it shows again.
fn after_frames(count: u32, action: impl FnOnce() + 'static) {
    fn next(count: u32, action: Box<dyn FnOnce()>) {
        if count == 0 { action() } else { request_animation_frame(move || next(count - 1, action)) }
    }
    next(count, Box::new(action));
}

/// Follows a number, but only once it has been quiet for a while. It is zero until there is something to follow.
pub fn settled(value: Memo<f64>, milliseconds: u64) -> Signal<f64> {
    let settled = RwSignal::new(0.0);
    let pause = Debounce::new(milliseconds);
    Effect::new(move || {
        let (now, before) = (value.get(), settled.get_untracked());
        if now == before {
            pause.cancel();
        } else if before == 0.0 {
            // The first one counts at once, when all that has a say in it had it.
            before_it_shows(move || {
                settled.try_set(value.try_get_untracked().unwrap_or_default());
            });
        } else {
            pause.run(move || settled.set(now));
        }
    });
    settled.into()
}

/// Runs when everything that has changed just now is on the page, and before anybody sees it. An animation frame
/// would be too late: WebKit often shows what is there before it.
pub fn before_it_shows(action: impl FnOnce() + 'static) {
    spawn_local(async move {
        tick().await;
        action();
    });
}

/// Calls `save` when the page is about to close, until the component is gone. If it returns
/// true, the browser asks whether to leave, which gives the saving time to finish.
pub fn on_leave(save: impl Fn() -> bool + 'static) {
    let handle = window_event_listener(leptos::ev::beforeunload, move |event| {
        if save() {
            event.prevent_default();
        }
    });
    on_cleanup(move || handle.remove());
}

/// Calls `listener` for every key pressed in the window, until the component is gone.
pub fn on_window_key(listener: impl Fn(web_sys::KeyboardEvent) + 'static) {
    let handle = window_event_listener(leptos::ev::keydown, listener);
    on_cleanup(move || handle.remove());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_never_pauses_is_saved_all_the_same() {
        let pause = |waited| pause_within(Duration::from_millis(500), SAVED_AFTER, waited).as_millis();
        assert_eq!([pause(0.0), pause(1_400.0)], [500, 500]);
        assert_eq!([pause(1_800.0), pause(2_000.0), pause(9_000.0)], [200, 0, 0]);
        assert_eq!(pause(-60_000.0), 500, "the clock was set back");
    }
}
