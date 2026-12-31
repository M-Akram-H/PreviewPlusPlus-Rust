//! `#tags` in running text.

use crate::syntax::tags;
use pulldown_cmark::{CowStr, Event};

/// Splits `words` so that every tag becomes a link. `starts_word` is false right after other text.
pub fn with_tags(words: CowStr<'_>, starts_word: bool) -> Vec<Event<'_>> {
    let mut events = Vec::new();
    let mut position = 0;
    for tag in tags(&words, starts_word) {
        events.push(Event::Text(words[position..tag.start].to_owned().into()));
        // A tag has only letters, digits and `_/-`, so nothing needs escaping.
        let name = &words[tag.start + 1..tag.end];
        events.push(Event::InlineHtml(format!("<a class=\"tag\" href=\"#\" data-tag=\"{name}\">#{name}</a>").into()));
        position = tag.end;
    }
    if position == 0 {
        return vec![Event::Text(words)];
    }
    events.push(Event::Text(words[position..].to_owned().into()));
    events
}
