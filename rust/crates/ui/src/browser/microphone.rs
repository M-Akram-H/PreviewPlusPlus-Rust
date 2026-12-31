//! Listens to the microphone, see `record.js`.

use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/record.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn start_recording(send: &JsValue, ended: &JsValue) -> Result<(), JsValue>;
    /// Nothing is heard for as long as it is paused.
    pub async fn pause_recording(is_paused: bool);
    /// All sound has been handed over when this is done.
    pub async fn stop_recording();
}

/// `send` gets about a second of sound at a time, as the server wants it. `ended` is called if the microphone is gone.
/// The problem is a sentence for the user.
pub async fn record(send: impl FnMut(Vec<u8>) + 'static, ended: impl FnOnce() + 'static) -> Result<(), String> {
    let mut send = send;
    let send = Closure::<dyn FnMut(Uint8Array)>::new(move |sound: Uint8Array| send(sound.to_vec())).into_js_value();
    let ended = Closure::once_into_js(ended);
    let problem = |error: JsValue| error.as_string().unwrap_or_else(|| "The microphone is not available.".to_owned());
    start_recording(&send, &ended).await.map_err(problem)
}
