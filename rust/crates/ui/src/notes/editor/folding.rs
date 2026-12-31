//! Folds away what is below a heading, while a note is written and while it is read.
//!
//! Swift: MarkdownFolding.swift

use super::Editor;
use crate::{
    browser::children,
    notes::{
        offsets::start_of_line,
        position::{line_at, top_line},
    },
};
use leptos::prelude::*;
use live::{Folds, Section};
use model::{markdown::Heading, session::MarkdownMode};
use web_sys::{Element, HtmlElement};

/// The arrow beside a heading.
const ARROW: &str = ".fold";

impl Editor {
    pub fn can_fold(self) -> bool {
        self.note.with(|note| !note.sections().is_empty())
    }

    /// The heading above the cursor, which may be in the same line. Reading, it is the one at the top of the page.
    pub fn toggle_fold_here(self) {
        let is_reading = untrack(|| self.document.mode()) == MarkdownMode::Read;
        let cursor = if is_reading {
            let line = top_line(self).unwrap_or(0);
            self.document.text.with_untracked(|text| start_of_line(text, line))
        } else {
            self.selection().start
        };
        let is_around = |section: &&Section| section.heading <= cursor && cursor < section.body.end;
        let around = self
            .note
            .with_untracked(|note| note.sections().iter().rev().find(is_around).map(|section| section.heading));
        around.into_iter().for_each(|heading| self.toggle_fold(heading));
        self.come_back();
    }

    /// The menu had the keyboard. Otherwise the browser would bring the cursor back to where it was, and open the fold.
    fn come_back(self) {
        if untrack(|| self.document.mode()) == MarkdownMode::Edit {
            self.focus();
        }
    }

    /// `heading` is where its line starts.
    pub fn toggle_fold(self, heading: usize) {
        let is_folded = |section: &Section| self.folds.with_untracked(|folds| folds.is_folded(section));
        let section =
            self.note.with_untracked(|note| note.sections().iter().find(|one| one.heading == heading).cloned());
        match section {
            Some(section) if is_folded(&section) => {
                self.folds.update(|folds| folds.unfold(&section));
                self.draw();
            }
            Some(section) => self.fold(std::slice::from_ref(&section)),
            None => {}
        }
    }

    pub fn fold_all(self) {
        let sections = self.note.with_untracked(|note| note.sections().to_vec());
        self.fold(&sections);
        self.come_back();
    }

    pub fn unfold_all(self) {
        self.folds.update(Folds::clear);
        self.draw();
        self.come_back();
    }

    fn fold(self, sections: &[Section]) {
        let selection = self.selection();
        let fold = |text: &String| self.folds.try_update(|folds| folds.fold(text, sections.iter(), &selection));
        // The cursor would open it again.
        if let Some(cursor) = self.document.text.with_untracked(fold).flatten() {
            self.put_cursor(cursor..cursor, cursor);
            self.moved();
        }
        self.draw();
    }

    /// Before the note is drawn: the folds go where their headings are now, and open around the cursor.
    pub(super) fn keep_folds(self) {
        if self.folds.with_untracked(Folds::is_empty) {
            return;
        }
        let (note, selection) = (self.note.get_untracked(), self.selection());
        let mut folds = self.folds.get_untracked();
        self.document.text.with_untracked(|text| folds.follow(text, note.sections(), &selection));
        if self.folds.with_untracked(|known| *known != folds) {
            self.folds.set(folds);
        }
    }

    /// Opens what a position is folded away in.
    fn unfold_around(self, position: usize) {
        let is_around = |section: &&Section| section.body.contains(&position);
        let around: Vec<_> =
            self.note.with_untracked(|note| note.sections().iter().filter(is_around).cloned().collect());
        if !self.folds.with_untracked(|folds| around.iter().any(|section| folds.is_folded(section))) {
            return;
        }
        self.folds.update(|folds| around.iter().for_each(|section| folds.unfold(section)));
        self.draw();
        self.fold_page();
    }

    pub fn unfold_line(self, line: usize) {
        let start = self.note.with_untracked(|note| note.start_of(line));
        start.into_iter().for_each(|start| self.unfold_around(start));
    }

    /// On the rendered page, everything below a heading is right behind it.
    pub fn fold_page(self) {
        let Some(page) = self.page.get_untracked() else { return };
        let sections = self.sections_by_slug();
        // How important the folded heading is that hides what comes now.
        let mut hiding: Option<u8> = None;
        for block in children(&page) {
            let level = level_of(&block);
            if level.is_some_and(|level| hiding.is_some_and(|hiding| level <= hiding)) {
                hiding = None;
            }
            let _ = block.class_list().toggle_with_force("away", hiding.is_some());
            let Some(level) = level else { continue };
            let section = sections.iter().find(|(slug, _)| *slug == block.id()).map(|(_, section)| section);
            let is_folded = section.is_some_and(|section| self.folds.with_untracked(|folds| folds.is_folded(section)));
            let _ = block.class_list().toggle_with_force("folded", is_folded);
            put_arrow(&block, section.is_some().then_some(is_folded));
            if is_folded && hiding.is_none() {
                hiding = Some(level);
            }
        }
    }

    /// An arrow of the rendered page was clicked.
    pub fn fold_by(self, arrow: &HtmlElement) {
        let heading = arrow.parent_element().map(|heading| heading.id());
        let section = self.sections_by_slug().into_iter().find(|(slug, _)| Some(slug) == heading.as_ref());
        section.into_iter().for_each(|(_, section)| self.toggle_fold(section.heading));
    }

    fn sections_by_slug(self) -> Vec<(String, Section)> {
        let headings = self.document.rendered.with_untracked(|note| note.headings.clone());
        self.note.with_untracked(|note| {
            let section = |heading: Heading| {
                let start = note.start_of(heading.line)?;
                Some((heading.slug, note.sections().iter().find(|section| section.heading == start)?.clone()))
            };
            headings.into_iter().filter_map(section).collect()
        })
    }

    /// Opens what an element of the rendered page is folded away in, so that one can go there.
    pub fn unfold_element(self, element: &Element) {
        if element.closest(".away").ok().flatten().is_some()
            && let Some(position) = line_at(self, element)
        {
            self.unfold_around(position);
        }
    }
}

/// 1 for `<h1>`.
fn level_of(block: &Element) -> Option<u8> {
    let name = block.tag_name();
    let level = name.strip_prefix(['H', 'h'])?.parse().ok()?;
    (1..=6).contains(&level).then_some(level)
}

/// `None` if there is nothing to fold.
fn put_arrow(heading: &Element, is_folded: Option<bool>) {
    let known = heading.query_selector(ARROW).ok().flatten();
    let Some(is_folded) = is_folded else { return known.into_iter().for_each(|arrow| arrow.remove()) };
    let arrow = known.or_else(|| {
        let arrow = document().create_element("span").ok()?;
        arrow.set_class_name("fold");
        let _ = arrow.set_attribute("role", "button");
        let _ = arrow.set_attribute("aria-label", "Fold or unfold");
        heading.insert_before(&arrow, heading.first_child().as_ref()).ok()?;
        Some(arrow)
    });
    if let Some(arrow) = arrow {
        let _ = arrow.set_attribute("aria-expanded", &(!is_folded).to_string());
    }
}
