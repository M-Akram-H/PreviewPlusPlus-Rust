use super::door;
use gloo_net::http::{Method, Request, RequestBuilder, Response};
use model::{
    app::{ApiError, ErrorCode},
    search::FindOptions,
};
use serde::{Serialize, de::DeserializeOwned};

pub type Result<T> = std::result::Result<T, ApiError>;

pub fn encode(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

/// The address of a WebSocket. Older browsers want all of it.
pub fn socket(address: &str) -> String {
    let origin = leptos::prelude::window().location().origin().unwrap_or_default();
    // "https" becomes "wss".
    format!("{}{address}", origin.replacen("http", "ws", 1))
}

/// What the find bar asks for, as a part of an address.
pub fn finding(query: &str, options: FindOptions) -> String {
    let FindOptions { match_case, whole_word, regex, relaxed } = options;
    let query = encode(query);
    format!("query={query}&match_case={match_case}&whole_word={whole_word}&regex={regex}&relaxed={relaxed}")
}

pub async fn get<T: DeserializeOwned>(address: &str) -> Result<T> {
    read(ask(|| RequestBuilder::new(address).build()).await?).await
}

/// One of the headers of an answer, without the answer itself.
pub async fn head(address: &str, name: &str) -> Option<String> {
    let answer = RequestBuilder::new(address).method(Method::HEAD).send().await.ok()?;
    answer.headers().get(name).filter(|_| answer.ok())
}

pub async fn post<T: DeserializeOwned>(address: &str, body: &impl Serialize) -> Result<T> {
    send(Method::POST, address, body).await
}

pub async fn put<T: DeserializeOwned>(address: &str, body: &impl Serialize) -> Result<T> {
    send(Method::PUT, address, body).await
}

pub async fn send<T: DeserializeOwned>(method: Method, address: &str, body: &impl Serialize) -> Result<T> {
    read(ask(|| RequestBuilder::new(address).method(method.clone()).json(body)).await?).await
}

/// Sends the password. Nothing waits for that, or it would wait forever.
pub async fn knock(address: &str, body: &impl Serialize) -> Result<()> {
    ask_once(|| RequestBuilder::new(address).method(Method::POST).json(body)).await.map(drop)
}

/// Sends a file as it is.
pub async fn upload<T: DeserializeOwned>(address: &str, file: &web_sys::Blob) -> Result<T> {
    read(ask(|| RequestBuilder::new(address).method(Method::POST).body(file.clone())).await?).await
}

/// Sends a file as it is and gets another one back.
pub async fn convert(address: &str, file: &web_sys::Blob) -> Result<Vec<u8>> {
    let response = ask(|| RequestBuilder::new(address).method(Method::POST).body(file.clone())).await?;
    response.binary().await.map_err(|error| failure(&error.to_string()))
}

type Sendable = std::result::Result<Request, gloo_net::Error>;

/// If the server wants to know the password first, the request waits for that and is sent again. The server looks at
/// the sign-in before anything else, so nothing happens twice.
async fn ask(request: impl Fn() -> Sendable) -> Result<Response> {
    loop {
        let sent = door::times_opened();
        match ask_once(&request).await {
            Err(error) if error.code == ErrorCode::NotSignedIn => door::refused(sent).await,
            answer => return answer,
        }
    }
}

async fn ask_once(request: impl Fn() -> Sendable) -> Result<Response> {
    let request = request().map_err(|error| failure(&error.to_string()))?;
    let response = request.send().await.map_err(|_| failure("The server does not answer. Is it still running?"))?;
    if response.ok() {
        return Ok(response);
    }
    let text = response.text().await.map_err(|error| failure(&error.to_string()))?;
    let plain = || failure(if text.is_empty() { "The server could not do that." } else { &text });
    Err(serde_json::from_str(&text).unwrap_or_else(|_| plain()))
}

async fn read<T: DeserializeOwned>(response: Response) -> Result<T> {
    let text = response.text().await.map_err(|error| failure(&error.to_string()))?;
    // Routes without a result answer with nothing at all.
    let text = if text.is_empty() { "null" } else { &text };
    serde_json::from_str(text).map_err(|_| failure("The server and this page are different versions. Reload the page."))
}

fn failure(message: &str) -> ApiError {
    ApiError { code: ErrorCode::Internal, message: message.to_owned() }
}
