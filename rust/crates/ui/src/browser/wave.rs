//! A change between light and dark that goes over a document from top to bottom, see `wave.js`.

use std::future::Future;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;
use web_sys::Element;

#[wasm_bindgen(module = "/js/wave.js")]
extern "C" {
    #[wasm_bindgen(js_name = wave)]
    fn start(places: Vec<Element>, change: &JsValue);
    /// Waits until all of these pictures can be drawn, but not forever.
    pub async fn fetched(addresses: Vec<String>);
    /// Waits until all of these pictures are shown in a place, but not forever.
    pub async fn arrived(place: &Element, addresses: Vec<String>);
}

/// Changes how the `places` look, in a wave if the browser can do that. The change is done once the new
/// look can be drawn. It must not begin before it is asked for: until then the old one is still needed.
pub fn wave(places: Vec<Element>, change: impl Future<Output = ()> + 'static) {
    let change = Closure::once_into_js(move || {
        future_to_promise(async move {
            change.await;
            Ok(JsValue::UNDEFINED)
        })
    });
    start(places, &change);
}
