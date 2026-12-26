use js_sys::JsString;

/// Without accents and capitals, so that two texts can be compared as people do.
pub fn folded(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    // An accent becomes a sign of its own, which can be left out.
    let taken_apart = String::from(JsString::from(text.to_lowercase()).normalize("NFD"));
    taken_apart.chars().filter(|sign| !('\u{300}'..='\u{36f}').contains(sign)).collect()
}
