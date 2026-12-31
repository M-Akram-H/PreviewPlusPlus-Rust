//! Parts of a line, and how a line begins.

use super::{Sheet, words::Item, words::units};
use crate::{
    WRONG,
    parse::{self, Kind, Part},
};
use highlight::{escaped, to_html};
use std::ops::Range;

/// What the HTML of an embedded note has in it.
const NOTE: &str = "class=\"note-embed\"";
/// Longer formulas stay as they are written.
const MAX_FORMULA: usize = 5000;

impl Sheet<'_> {
    pub(super) fn part(&mut self, part: &Part, is_touched: bool) {
        match &part.kind {
            Kind::Heading { level } => self.heading(&part.range, *level, is_touched),
            Kind::Rule => self.rule(&part.range, is_touched),
            Kind::Quote => self.quote(&part.range, is_touched),
            Kind::Item(item) => self.item(&part.range, item),
            Kind::Callout => self.callout(&part.range, is_touched),
            Kind::Code { language, is_fenced } => self.code(&part.range, language, *is_fenced, is_touched),
            Kind::HtmlBlock => self.html(&part.range, is_touched),
            Kind::Properties => self.properties(&part.range, is_touched),
            Kind::Table { columns, head } => self.table(&part.range, columns, *head, is_touched),
            Kind::Embed { label, .. } => self.embed(&part.range, label, is_touched),
            _ => self.word(part, is_touched),
        }
    }

    /// Something within a line.
    pub(super) fn word(&mut self, part: &Part, is_touched: bool) {
        let range = part.range.clone();
        match &part.kind {
            Kind::Styled { class, signs } => {
                self.add(range.clone(), Item::class(class));
                if range.len() > 2 * signs {
                    self.signs(range.start..range.start + signs, is_touched);
                    self.signs(range.end - signs..range.end, is_touched);
                }
            }
            Kind::Link { class, label, .. } => {
                self.add(range.clone(), Item::class(if is_touched { "link" } else { class }));
                if !is_touched {
                    self.add(range.start..label.start, Item::hidden());
                    self.add(label.end..range.end, Item::hidden());
                }
            }
            Kind::Tag => self.add(range, Item::class("tag")),
            Kind::Formula { is_display } => self.formula(range, *is_display, is_touched),
            Kind::Picture => self.picture(range, is_touched),
            Kind::Escape => self.signs(range.start..range.start + 1, is_touched),
            Kind::Html => self.add(range, Item::class(if is_touched { "html" } else { "html quiet" })),
            Kind::Comment | Kind::Aside => {
                self.add(range, Item::class(if is_touched { "comment" } else { "comment quiet" }));
            }
            Kind::BlockName => self.add(range, Item::class(if is_touched { "block-name" } else { "block-name quiet" })),
            Kind::Footnote => {
                self.add(range.clone(), Item::class("inline-note"));
                self.signs(range.start..range.start + 2, is_touched);
                self.signs(range.end - 1..range.end, is_touched);
            }
            _ => {}
        }
    }

    /// Characters that shape the text but are not part of it.
    fn signs(&mut self, range: Range<usize>, is_touched: bool) {
        self.add(range, if is_touched { Item::class("sign") } else { Item::hidden() });
    }

    fn heading(&mut self, range: &Range<usize>, level: usize, is_touched: bool) {
        const LEVELS: [&str; 6] = ["h1", "h2", "h3", "h4", "h5", "h6"];
        let line = self.note.line_at(range.start);
        self.class(line, LEVELS[level - 1]);
        let is_blank = |line: usize| line < self.note.lines.len() && self.line(line).is_empty();
        let (follows_blank, precedes_blank) = (line > 0 && is_blank(line - 1), is_blank(line + 1));
        if follows_blank {
            self.class(line, "after-blank");
        }
        if precedes_blank {
            self.class(line, "before-blank");
        }
        let sections = self.note.sections();
        if let Ok(index) = sections.binary_search_by_key(&range.start, |section| section.heading) {
            let section = &sections[index];
            let is_folded = self.view.folds.is_folded(section);
            if is_folded {
                self.class(line, "folded");
            }
            self.looks[line].before = format!(
                "<span class=\"fold\" contenteditable=\"false\" data-length=\"0\" role=\"button\" aria-label=\"Fold or unfold\" aria-expanded=\"{}\"></span>",
                !is_folded
            );
        }
        let words = self.text[range.start + level..range.end].trim_start();
        if !words.is_empty() {
            self.signs(range.start..range.end - words.len(), is_touched);
        }
    }

    fn rule(&mut self, range: &Range<usize>, is_touched: bool) {
        if !is_touched {
            self.class(self.note.line_at(range.start), "rule");
        }
        self.signs(range.clone(), is_touched);
    }

    pub(super) fn quote(&mut self, range: &Range<usize>, is_touched: bool) {
        self.class(self.note.line_at(range.start), "quote");
        let words = self.text[range.start + 1..range.end].trim_start();
        let signs = range.start..range.end - words.len();
        self.add(signs, if is_touched { Item::class("sign hanging") } else { Item::hidden() });
    }

    fn item(&mut self, range: &Range<usize>, item: &parse::Item) {
        const BULLETS: [&str; 3] = ["dot", "ring", "square"];
        let line = self.note.line_at(range.start);
        let marker = range.start + item.indent..range.start + item.indent + item.marker;
        self.class(line, "item");
        // The signs are never seen, only what they stand for. Numbers are both.
        if item.is_ordered {
            self.class(line, "ordered");
            self.add(range.start..marker.start, Item::hidden());
            self.add(marker, Item::class("sign"));
        } else {
            self.add(range.start..marker.end, Item::hidden());
        }
        let look = &mut self.looks[line];
        look.signs = item.indent + if item.is_ordered { 0 } else { item.marker };
        look.attributes = format!(" style=\"--depth: {}; --digits: {}\"", item.depth, item.marker.saturating_sub(2));
        match item.task {
            Some(is_done) => {
                look.before = format!(
                    "<span class=\"task\" contenteditable=\"false\" data-length=\"0\" role=\"checkbox\" aria-checked=\"{is_done}\"></span>"
                );
            }
            None if !item.is_ordered => look.classes.push(BULLETS[item.depth % BULLETS.len()]),
            None => {}
        }
    }

    fn formula(&mut self, range: Range<usize>, is_display: bool, is_touched: bool) {
        let signs = if is_display { 2 } else { 1 };
        let source = &self.text[range.start + signs..range.end - signs];
        let is_wrong = |sheet: &Self| {
            sheet
                .view
                .marks
                .iter()
                .any(|(mark, class)| *class == WRONG && mark.start < range.end && range.start < mark.end)
        };
        let is_drawn = !is_touched && !source.trim().is_empty() && source.len() <= MAX_FORMULA && !is_wrong(self);
        let lines = self.lines(&range);
        let whole = self.line(lines.start).start..self.line(lines.end - 1).end;
        let is_alone = is_display && range == whole;
        if !is_drawn {
            if is_alone {
                self.source(lines);
            } else {
                self.add(range, Item::class("source"));
            }
            return;
        }
        let kind = if is_display { "" } else { " data-inline" };
        let html = format!("<span class=\"formula\" data-latex=\"{}\"{kind}></span>", escaped(source));
        if is_alone {
            // Behind the first line break, if the formula has lines of its own.
            let target = range.start + signs + usize::from(source.starts_with('\n'));
            self.block(lines, "formula-block", target, html);
        } else if lines.len() == 1 {
            self.add(range, Item::instead(html, signs));
        } else {
            self.add(range, Item::class("source"));
        }
    }

    /// An embedded note stands in place of its line. Everywhere else it is a link, and so is what cannot be shown.
    ///
    /// Swift: prepareLiveElements in MarkdownEditorCoordinator+Live.swift
    fn embed(&mut self, range: &Range<usize>, label: &Range<usize>, is_touched: bool) {
        let source = &self.text[range.clone()];
        let lines = self.lines(range);
        let is_alone = lines.len() == 1 && self.text[self.line(lines.start)].trim() == source;
        if is_alone && !is_touched && self.view.with_pictures {
            // A note that is missing, or shows this one, comes back as a link.
            if let Some(html) = self.rendered(source).filter(|html| html.contains(NOTE)) {
                return self.block(lines, "note-block rendered", range.start + 3, html);
            }
        }
        self.add(range.clone(), Item::class("link"));
        if !is_touched {
            self.add(range.start..label.start, Item::hidden());
            self.add(label.end..range.end, Item::hidden());
        }
    }

    /// Pictures lie below the line that names them.
    fn picture(&mut self, range: Range<usize>, is_touched: bool) {
        let source = &self.text[range.clone()];
        let is_shown = !is_touched && self.view.with_pictures;
        let html = if is_shown { self.rendered(source) } else { None };
        let Some(html) = html else { return self.add(range, Item::class("quiet")) };
        let line = self.note.line_at(range.start);
        let at = units(&self.text[self.line(line).start..range.start]);
        self.looks[line].after.push_str(&format!(
            "<div class=\"picture rendered\" contenteditable=\"false\" data-length=\"0\" data-at=\"{at}\">{html}</div>"
        ));
        self.add(range, Item::hidden());
    }

    /// Adds coloured code.
    pub(super) fn colors(&mut self, range: Range<usize>, language: &str) {
        let source = &self.text[range.clone()];
        let spans =
            if language == "mermaid" { mermaid::colors(source) } else { highlight::code::spans(language, source) };
        for (span, token) in spans {
            self.add(range.start + span.start..range.start + span.end, Item::class(token.class()));
        }
    }

    /// What was rendered for a source. If nothing was yet, it is asked for.
    pub(super) fn rendered(&mut self, source: &str) -> Option<String> {
        let known = self.view.rendered.get(source).cloned();
        if known.is_none() && !self.missing.iter().any(|missing| missing == source) {
            self.missing.push(source.to_owned());
        }
        known.filter(|html| !html.is_empty())
    }
}

/// `text` for people who cannot see the picture.
pub(super) fn label(text: &str) -> String {
    format!(" aria-label=\"{}\"", to_html(text, &[]))
}
