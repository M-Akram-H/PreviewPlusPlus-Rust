use leptos::{html::ElementType, prelude::*};
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, ResizeObserver};

/// Calls `listener` whenever the cursor or the selection of the page changes, until the component is gone.
pub fn on_selection_change(listener: impl Fn() + 'static) {
    let listener = Closure::<dyn Fn()>::new(listener);
    let page = document();
    let _ = page.add_event_listener_with_callback("selectionchange", listener.as_ref().unchecked_ref());
    let listening = SendWrapper::new((page, listener));
    on_cleanup(move || {
        let (page, listener) = &*listening;
        let _ = page.remove_event_listener_with_callback("selectionchange", listener.as_ref().unchecked_ref());
    });
}

/// Hears of every key in the window before anything else does, until the component is gone.
pub fn on_first_key(listener: impl Fn(web_sys::KeyboardEvent) + 'static) {
    let listener = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(listener);
    let target = window();
    let _ = target.add_event_listener_with_callback_and_bool("keydown", listener.as_ref().unchecked_ref(), true);
    let listening = SendWrapper::new((target, listener));
    on_cleanup(move || {
        let (target, listener) = &*listening;
        let _ = target.remove_event_listener_with_callback_and_bool("keydown", listener.as_ref().unchecked_ref(), true);
    });
}

/// Hears of every new size of an element until it is dropped.
struct Watch {
    observer: ResizeObserver,
    _callback: Closure<dyn Fn()>,
}

impl Watch {
    fn new(element: &Element, changed: impl Fn() + 'static) -> Option<Self> {
        let callback = Closure::<dyn Fn()>::new(changed);
        let observer = ResizeObserver::new(callback.as_ref().unchecked_ref()).ok()?;
        observer.observe(element);
        Some(Self { observer, _callback: callback })
    }
}

impl Drop for Watch {
    /// Otherwise the browser would go on, and call something that is gone.
    fn drop(&mut self) {
        self.observer.disconnect();
    }
}

/// Calls `changed` whenever an element has got another size, also when it shows or hides, and before anybody sees that.
pub fn on_resize<E>(node: NodeRef<E>, changed: impl Fn() + Clone + 'static)
where
    E: ElementType,
    E::Output: JsCast + Clone + 'static,
{
    let watch = StoredValue::new_local(None::<Watch>);
    let changed = SendWrapper::new(changed);
    Effect::new(move || {
        let Some(element) = node.get() else { return };
        watch.set_value(Watch::new(&element.unchecked_into(), (*changed).clone()));
    });
}

/// The inner size of an element, kept up to date. Hidden elements keep their last size.
pub fn use_size<E>(node: NodeRef<E>) -> Signal<(f64, f64)>
where
    E: ElementType,
    E::Output: JsCast + Clone + 'static,
{
    let size = RwSignal::new((0.0, 0.0));
    // Goes together with the component. A second one takes the place of the first, as the same element is often
    // announced twice.
    let watch = StoredValue::new_local(None::<Watch>);
    Effect::new(move || {
        let Some(element) = node.get() else { return };
        let element: Element = element.unchecked_into();
        let measured = SendWrapper::new(element.clone());
        let measure = move || {
            let now = (f64::from(measured.client_width()), f64::from(measured.client_height()));
            if now.0 > 0.0 && size.get_untracked() != now {
                size.set(now);
            }
        };
        measure();
        watch.set_value(Watch::new(&element, measure));
    });
    size.into()
}
