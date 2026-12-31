use model::{link::LinkTarget, search::Place};
use percent_encoding::percent_decode_str;

/// Knows the workspace, so the renderer does not have to.
pub trait Resolver {
    /// `target` is as written in the note `from`, without its anchor. `wiki` links may name a note anywhere in the
    /// workspace.
    fn resolve(&self, target: &str, wiki: bool, from: &str) -> Option<String>;
    /// Why a link in the note `from` leads nowhere, if nobody can write a note there.
    fn problem(&self, _target: &str, _wiki: bool, _from: &str) -> Option<String> {
        None
    }
    /// The text of another note, to show it in this one.
    fn note(&self, _path: &str) -> Option<String> {
        None
    }
    /// Address of a file's content.
    fn file_url(&self, path: &str) -> String;
    /// Address of a picture of one PDF page, counted from zero.
    fn pdf_page_url(&self, path: &str, page: usize) -> String;
}

/// Splits `Note.md#Heading`. Markdown links are percent-encoded, wikilinks are not.
pub fn split_anchor(target: &str, wiki: bool) -> (String, Option<String>) {
    // Splitting comes first, so that `%23` in a file name is not taken for the separator.
    let (path, anchor) = match target.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.trim()).filter(|anchor| !anchor.is_empty())),
        None => (target, None),
    };
    let decode = |text: &str| {
        if wiki { text.trim().to_owned() } else { percent_decode_str(text.trim()).decode_utf8_lossy().into_owned() }
    };
    (decode(path), anchor.map(decode))
}

/// Resolves a whole link, anchor included. A bare `#Heading` stays in the same note.
pub(crate) fn link_target(resolver: &dyn Resolver, target: &str, wiki: bool, note: &str) -> LinkTarget {
    let (path, anchor) = split_anchor(target, wiki);
    let keep = |anchor: String| {
        // `^name` is a paragraph.
        let is_known = anchor.starts_with('^') || Place::from_anchor(&anchor).is_some();
        if is_known { anchor } else { crate::syntax::slug(crate::excerpt::last_part(&anchor)) }
    };
    let anchor = anchor.map(keep);
    let path = if path.is_empty() { Some(note.to_owned()) } else { resolver.resolve(&path, wiki, note) };
    LinkTarget { path, anchor }
}

/// Links that leave the workspace.
pub(crate) fn is_external(target: &str) -> bool {
    let lower = target.to_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
}
