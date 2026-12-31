//! Files shown inside a note: pictures, PDF pages, sound, video and other notes.
//!
//! Swift: MarkdownFileEmbed.swift

use super::{Renderer, Whole, link_attributes};
use crate::{
    excerpt::excerpt,
    resolver::{is_external, link_target, split_anchor},
};
use model::{embed::Embed, file::file_stem, pdf::PdfEmbed};
use pulldown_cmark::{Event, Tag, TagEnd};
use std::ops::Range;

/// Notes in notes in notes come to an end here.
const MAX_DEPTH: usize = 4;
/// Longer notes are not shown in others.
const MAX_LENGTH: usize = 2_000_000;
/// While a note is written, more of another one than this would only be in the way.
const MAX_SHOWN_LENGTH: usize = 20_000;

/// The part of a note that another note shows.
struct EmbeddedNote {
    path: String,
    title: String,
    text: String,
}

impl<'a> Renderer<'a> {
    /// `range` is where all of `![[slides.pdf#page=2|300]]` or `![text|300](picture.png)` stands.
    pub(super) fn embed(&mut self, target: &str, wiki: bool, range: Range<usize>) {
        let source: &'a str = &self.text[range.clone()];
        let (name, anchor) = split_anchor(target, wiki);
        let kind = Embed::of(&name, wiki);
        let is_link = matches!(kind, Embed::Note | Embed::Link) && !is_external(target) && (wiki || !name.is_empty());
        if is_link && !target.starts_with("data:") {
            if kind == Embed::Note && self.embedded_note(target, wiki, range.clone()) {
                return;
            }
            return self.embedded_link(target, wiki, source);
        }
        let (description, width) = description(source, wiki);
        let description = highlight::to_html(&description, &[]);
        let width = width.map(|width| format!(" width=\"{width}\"")).unwrap_or_default();
        let picture = |url: &str| {
            let url = highlight::to_html(url, &[]);
            format!("<img src=\"{url}\" alt=\"{description}\"{width} loading=\"lazy\">")
        };

        if self.style.is_alone {
            let name = highlight::to_html(name.rsplit('/').next().unwrap_or_default(), &[]);
            return self.raw(format!("<span class=\"blocked\">🖼 {name}</span>"));
        }
        if is_external(target) {
            let html = if self.style.remote_images {
                picture(target)
            } else {
                format!("<span class=\"blocked\">Picture from the internet not loaded: {description}</span>")
            };
            return self.raw(html);
        }
        let Some(path) = self.resolver.resolve(&name, wiki, self.path) else {
            if matches!(kind, Embed::Sound | Embed::Video) {
                return self.embedded_link(target, wiki, source);
            }
            let problem = if kind == Embed::Pdf { "PDF not found or outside the workspace" } else { "File not found" };
            let name = highlight::to_html(&name, &[]);
            return self.raw(format!("<span class=\"blocked\">{problem}: {name}</span>"));
        };
        let attribute = highlight::to_html(&path, &[]);
        let html = match kind {
            Embed::Sound | Embed::Video => {
                let element = if kind == Embed::Sound { "audio" } else { "video" };
                let url = highlight::to_html(&self.resolver.file_url(&path), &[]);
                let name = highlight::to_html(path.rsplit('/').next().unwrap_or_default(), &[]);
                format!(
                    "<span class=\"media\"><{element} src=\"{url}\" title=\"{name}\" preload=\"metadata\" controls>\
                     </{element}></span>"
                )
            }
            Embed::Pdf => {
                let PdfEmbed { page, height } = PdfEmbed::of(anchor.as_deref());
                let image = picture(&self.resolver.pdf_page_url(&path, page));
                let link = format!(
                    "<a class=\"document embed\" href=\"#\" data-path=\"{attribute}\" data-anchor=\"page={}\">{image}</a>",
                    page + 1
                );
                if self.is_embedded() {
                    link
                } else {
                    // In the window, a small viewer takes the place of the picture.
                    let source = highlight::to_html(source, &[]);
                    format!(
                        "<span class=\"pdf-embed\" data-source=\"{source}\" data-page=\"{page}\" data-height=\"{height}\">\
                         {link}</span>"
                    )
                }
            }
            _ => picture(&self.resolver.file_url(&path)),
        };
        self.raw(html);
    }

    /// What has no place where it stands, or does not exist, is a link there.
    fn embedded_link(&mut self, target: &str, wiki: bool, source: &str) {
        let label = match (wiki, description(source, wiki).0) {
            (true, label) if !source.contains('|') => label_of(&label).to_owned(),
            (_, label) if label.is_empty() => target.to_owned(),
            (_, label) => label,
        };
        self.open_link(target, wiki);
        self.close_link(&label);
    }

    /// Whether there was a note to show. Only a line of its own has room for one.
    fn embedded_note(&mut self, target: &str, wiki: bool, range: Range<usize>) -> bool {
        if !self.in_paragraph || !self.is_alone_in_line(&range) {
            return false;
        }
        let Some(note) = self.load(target, wiki) else { return false };
        let id = format!("{}#{}", note.path, note.title);
        if self.whole.around.len() >= MAX_DEPTH || self.whole.around.contains(&id) {
            return false;
        }
        let link = link_target(self.resolver, target, wiki, self.path);
        let whole = Whole { around: self.whole.around.iter().cloned().chain([id]).collect() };
        let inner = super::render_in(&note.text, &note.path, self.resolver, self.style, whole);
        self.note.has_math |= inner.has_math;
        self.note.has_diagrams |= inner.has_diagrams;

        // It is no part of the paragraph around it.
        self.leave_paragraph();
        let mark = self.mark(&range);
        self.raw(format!("<div class=\"note-embed\"{mark}>"));
        let title = highlight::to_html(&note.title, &[]);
        self.remember_link(target, &link, &note.title);
        let place = link_attributes(link.path.as_deref(), link.anchor.as_deref());
        self.raw(format!("<a class=\"document note-embed-title\" href=\"#\"{place}>{title}</a>{}</div>", inner.html));
        self.after_box = true;
        true
    }

    fn load(&self, target: &str, wiki: bool) -> Option<EmbeddedNote> {
        if self.style.is_alone {
            return None;
        }
        let (name, anchor) = split_anchor(target, wiki);
        let path =
            if name.is_empty() { self.path.to_owned() } else { self.resolver.resolve(&name, wiki, self.path)? };
        let text = self.resolver.note(&path).filter(|text| text.len() <= MAX_LENGTH)?;
        let mut text = text[excerpt(&text, anchor.as_deref())?].to_owned();
        if self.style.is_block && text.len() > MAX_SHOWN_LENGTH {
            let end = text.floor_char_boundary(MAX_SHOWN_LENGTH);
            text.truncate(text[..end].rfind('\n').unwrap_or(end));
        }
        let name = file_stem(&path);
        let title = match anchor.filter(|anchor| !anchor.starts_with('^')) {
            Some(anchor) => format!("{name} › {}", anchor.replace('#', " › ")),
            None => name.to_owned(),
        };
        Some(EmbeddedNote { title, text, path })
    }

    /// Whether nothing else stands in the line, except for the signs of quotes.
    fn is_alone_in_line(&self, range: &Range<usize>) -> bool {
        let start = self.text[..range.start].rfind('\n').map_or(0, |index| index + 1);
        let before = self.text[start..range.start].trim_matches([' ', '\t', '>']);
        let after = self.text[range.end..].split('\n').next().unwrap_or_default();
        before.is_empty() && after.trim().is_empty()
    }

    /// Ends the paragraph that is open. One with nothing in it was never there.
    fn leave_paragraph(&mut self) {
        while matches!(self.events.last(), Some(Event::HardBreak | Event::SoftBreak)) {
            self.events.pop();
        }
        let is_empty = match self.events.last() {
            Some(Event::Start(Tag::Paragraph)) => true,
            Some(Event::InlineHtml(html)) => html.starts_with("<p") && !html.starts_with("<pre"),
            _ => false,
        };
        if !is_empty {
            self.events.push(Event::End(TagEnd::Paragraph));
        } else if self.events.pop().is_some() && self.style.marks_blocks {
            self.note.blocks.pop();
        }
    }
}

/// `Note#^name` names a block that nobody has to read about.
pub(super) fn label_of(target: &str) -> &str {
    match target.find("#^") {
        Some(0) => &target[1..],
        Some(index) => &target[..index],
        None => target,
    }
}

/// The part after `|` is a width if it is a number and a description otherwise.
fn description(source: &str, wiki: bool) -> (String, Option<u32>) {
    let inner = if wiki {
        source.trim_start_matches("![[").trim_end_matches("]]").to_owned()
    } else {
        unescaped(source.trim_start_matches("![").split("](").next().unwrap_or_default())
    };
    match inner.rsplit_once('|') {
        // In a table, there is a backslash before the bar.
        Some((before, after)) => match after.trim().parse() {
            Ok(width) => (
                before.trim_end_matches('\\').trim().to_owned(),
                Some(width).filter(|width| (1..=10_000).contains(width)),
            ),
            Err(_) => (after.trim().to_owned(), None),
        },
        None => (inner, None),
    }
}

/// Without the backslashes that make letters out of signs.
fn unescaped(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut plain = String::with_capacity(text.len());
    while let Some(char) = chars.next() {
        let next = chars.next_if(|next| char == '\\' && next.is_ascii_punctuation());
        plain.push(next.unwrap_or(char));
    }
    plain
}
