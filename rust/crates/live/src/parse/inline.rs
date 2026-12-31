//! Parts within a line.

use super::{Kind, Part, Reader};
use model::embed::Embed;
use pulldown_cmark::{Event, LinkType, Tag};
use std::ops::Range;

impl Reader<'_> {
    pub(super) fn open(&mut self, tag: &Tag<'_>, range: Range<usize>) {
        let source = &self.text[range.clone()];
        let kind = match tag {
            Tag::Strong => Kind::Styled { class: "strong", signs: 2 },
            Tag::Emphasis => Kind::Styled { class: "em", signs: 1 },
            Tag::Strikethrough => Kind::Styled { class: "strike", signs: if source.starts_with("~~") { 2 } else { 1 } },
            Tag::Link { link_type, dest_url, .. } => Kind::Link {
                class: "link",
                label: label(*link_type, source, range.start),
                target: dest_url.to_string(),
            },
            _ => return,
        };
        let mut part = Part::new(range.clone(), kind);
        // `***both***` is one inside of the other, and all its stars belong together.
        if let Some(outer) = self.open.last().map(|index| &self.parts[*index])
            && let Kind::Styled { signs, .. } = outer.kind
            && (outer.range.start + signs, outer.range.end) == (range.start, range.end + signs)
        {
            part.touch = outer.touch.clone();
        }
        self.open.push(self.parts.len());
        self.parts.push(part);
    }

    pub(super) fn close(&mut self) {
        self.open.pop();
    }

    /// `![[Note]]` or `![label](chart.png)`
    pub(super) fn embed(&mut self, link: LinkType, target: &str, range: Range<usize>) {
        let is_wikilink = matches!(link, LinkType::WikiLink { .. });
        let path = target.split('#').next().unwrap_or_default();
        let is_outside = target.contains("://") || target.starts_with("data:");
        let kind = match Embed::of(path, is_wikilink) {
            // Whoever embeds a file that is no picture by the sign for pictures means a picture that has no ending.
            Embed::Note | Embed::Link if !is_outside && (is_wikilink || !path.is_empty()) => Kind::Embed {
                label: label(link, &self.text[range.start + 1..range.end], range.start + 1),
                target: target.to_owned(),
            },
            _ => Kind::Picture,
        };
        self.parts.push(Part::new(range, kind));
    }

    /// Something that has nothing inside.
    pub(super) fn word(&mut self, event: &Event<'_>, range: Range<usize>) {
        let source = &self.text[range.clone()];
        let kind = match event {
            // Around an inner link, the end of the label was only a guess.
            Event::Text(_) | Event::SoftBreak | Event::HardBreak => return self.escape(range.start),
            Event::Code(_) => {
                let signs = source.len() - source.trim_start_matches('`').len();
                Kind::Styled { class: "code", signs }
            }
            Event::InlineMath(_) => Kind::Formula { is_display: false },
            Event::DisplayMath(_) => Kind::Formula { is_display: true },
            Event::InlineHtml(html) if html.starts_with("<!--") => Kind::Comment,
            Event::InlineHtml(_) => Kind::Html,
            Event::FootnoteReference(_) => return self.footnote(range),
            _ => return,
        };
        self.parts.push(Part::new(range, kind));
    }

    /// `[^1]`, where it is mentioned and where it is explained.
    pub(super) fn footnote(&mut self, range: Range<usize>) {
        let source = &self.text[range.start..];
        if let Some(end) = source.find(']').filter(|end| *end > 2 && source.starts_with("[^")) {
            let label = range.start + 2..range.start + end;
            let kind = Kind::Link { class: "footnote", label, target: String::new() };
            self.parts.push(Part::new(range.start..range.start + end + 1, kind));
        }
    }

    /// The parser reports `\*` as words that begin behind the backslash.
    fn escape(&mut self, start: usize) {
        let is_escaped = self.text[..start].ends_with('\\')
            && self.text[start..].starts_with(|char: char| char.is_ascii_punctuation());
        if is_escaped {
            self.parts.push(Part::new(start - 1..start + 1, Kind::Escape));
        }
    }
}

/// The part of a link that is read.
fn label(kind: LinkType, source: &str, start: usize) -> Range<usize> {
    let end = source.len();
    let label = match kind {
        LinkType::WikiLink { .. } => {
            let end = end.saturating_sub(2);
            match (source.find('|').filter(|pipe| pipe + 1 < end), source.find("#^")) {
                (Some(pipe), _) => pipe + 1..end,
                // `Note#^name` names a block that nobody has to read about.
                (None, Some(2)) => 3..end,
                (None, Some(name)) => 2..name,
                (None, None) => 2..end,
            }
        }
        LinkType::Autolink | LinkType::Email => 1..end - 1,
        _ => 1..closing_bracket(source).unwrap_or(end),
    };
    if label.start >= label.end { start..start + end } else { start + label.start..start + label.end }
}

/// Where the `]` is that belongs to the first `[`.
fn closing_bracket(source: &str) -> Option<usize> {
    let mut depth = 0;
    let mut is_escaped = false;
    for (index, char) in source.char_indices() {
        match char {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '[' => depth += 1,
            ']' if depth == 1 => return Some(index),
            ']' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Adds what the parser does not know: `==marked==` and `#tags`.
pub fn find(text: &str, parts: &mut Vec<Part>) {
    let is_taken = |part: &&Part| {
        part.is_solid()
            || matches!(part.kind, Kind::Link { .. } | Kind::Picture | Kind::Embed { .. } | Kind::Html | Kind::Callout)
            || matches!(part.kind, Kind::Styled { class: "code", .. })
    };
    let mut taken: Vec<Range<usize>> = parts.iter().filter(is_taken).map(|part| part.range.clone()).collect();
    taken.sort_unstable_by_key(|range| range.start);
    let is_free = |offset: usize| {
        let before = taken.partition_point(|range| range.start <= offset);
        !taken[..before].iter().rev().take(4).any(|range| range.contains(&offset))
    };
    let mut found = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let mut position = 0;
        while let Some(length) = line[position..].find("==").and_then(|offset| {
            position += offset;
            marked(&line[position..])
        }) {
            let range = start + position..start + position + length;
            if length > 4 && is_free(range.start) && is_free(range.end - 1) {
                found.push(Part::new(range, Kind::Styled { class: "marked", signs: 2 }));
            }
            position += length;
        }
        for (index, _) in line.match_indices('#') {
            let is_start = line[..index].chars().next_back().is_none_or(char::is_whitespace);
            if let Some(length) = tag(&line[index..]).filter(|_| is_start && is_free(start + index)) {
                found.push(Part::new(start + index..start + index + length, Kind::Tag));
            }
        }
        start += line.len() + 1;
    }
    if !found.is_empty() {
        parts.append(&mut found);
        parts.sort_by_key(|part| (part.range.start, std::cmp::Reverse(part.range.end)));
    }
}

/// The length of the `==words==` that `text` begins with, or 2 to look behind these signs.
fn marked(text: &str) -> Option<usize> {
    let inner = text.get(2..)?;
    let end = inner.find('=')?;
    Some(if end > 0 && inner[end..].starts_with("==") { end + 4 } else { 2 })
}

/// The length of the `#tag` that `text` begins with.
///
/// Swift: tagPattern in WorkspaceLinkParser.swift
pub fn tag(text: &str) -> Option<usize> {
    let name = text.strip_prefix('#')?;
    let is_part = |char: char| char.is_alphanumeric() || "_/-".contains(char) || is_accent(char);
    let name = &name[..name.find(|char| !is_part(char)).unwrap_or(name.len())];
    let is_number = |char: char| char.is_numeric() || "_/-".contains(char);
    let has_letter = name.trim_start_matches(is_number).starts_with(char::is_alphabetic);
    // `#0a0a0a` is a colour.
    let is_colour = name.starts_with(|char: char| char.is_ascii_digit())
        && matches!(name.len(), 3 | 4 | 6 | 8)
        && name.chars().all(|char| char.is_ascii_hexdigit());
    (has_letter && !is_colour).then_some(1 + name.len())
}

/// Letters of some languages, and those that some computers store in two pieces, have their accents on their own.
fn is_accent(char: char) -> bool {
    matches!(char, '\u{300}'..='\u{36f}' | '\u{900}'..='\u{903}' | '\u{93a}'..='\u{94f}' | '\u{e31}'..='\u{e4e}')
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn parts(text: &str) -> Vec<(&str, Kind)> {
        Note::of(text, true).parts.into_iter().map(|part| (&text[part.range], part.kind)).collect()
    }

    #[test]
    fn signs_are_measured() {
        let styled = |class, signs| Kind::Styled { class, signs };
        assert_eq!(
            parts("**a *b*** ~~c~~ ``d`` ==e=="),
            [
                ("**a *b***", styled("strong", 2)),
                ("*b*", styled("em", 1)),
                ("~~c~~", styled("strike", 2)),
                ("``d``", styled("code", 2)),
                ("==e==", styled("marked", 2)),
            ]
        );
    }

    #[test]
    fn both_styles_are_touched_together() {
        let note = Note::of("***a***", true);
        assert!(note.parts.iter().all(|part| part.touch == (0..7)), "{note:?}");
    }

    #[test]
    fn links_know_their_label() {
        let text = "[a *b*](c.md) [[N|n]] [[Mimas]] <https://a.b> [^1]\n\n[^1]: x";
        let labels: Vec<&str> = Note::of(text, true)
            .parts
            .into_iter()
            .filter_map(|part| if let Kind::Link { label, .. } = part.kind { Some(&text[label]) } else { None })
            .collect();
        assert_eq!(labels, ["a *b*", "n", "Mimas", "https://a.b", "1", "1"]);
    }

    #[test]
    fn tags_and_marks_stay_out_of_code_and_links() {
        assert_eq!(parts("#ring/a x#y `#b` [#c](d) `==e==`").iter().filter(|part| part.1 == Kind::Tag).count(), 1);
        assert_eq!(parts("a == b = c").len(), 0);
    }

    #[test]
    fn tags_may_begin_with_a_number_but_colours_are_none() {
        for text in ["#2024/exam", "#3d", "#übung", "#_a", "#a-1/b", "#u\u{308}ben", "#abc"] {
            assert_eq!(tag(&format!("{text}, x")), Some(text.len()), "{text}");
        }
        for text in ["#0a0a0a", "#123", "#1f1", "#00ff00aa", "#", "# a", "#-", "#2024-10"] {
            assert_eq!(tag(text), None, "{text}");
        }
    }

    #[test]
    fn embedded_files_are_pictures_or_links() {
        let embed = |label, target: &str| (label, target.to_owned());
        let found = |text: &str| {
            let found = Note::of(text, true).parts.into_iter().next().map(|part| part.kind);
            match found {
                Some(Kind::Embed { label, target }) => Some((text[label].to_owned(), target)),
                _ => None,
            }
        };
        let expected = |label: &str, target| Some(embed(label.to_owned(), target));
        assert_eq!(found("![[Note#Part]]"), expected("Note#Part", "Note#Part"));
        assert_eq!(found("![[Note#^a|this]]"), expected("this", "Note#^a"));
        assert_eq!(found("![[Letter.docx]]"), expected("Letter.docx", "Letter.docx"));
        assert_eq!(found("![see](a/Note.md)"), expected("see", "a/Note.md"));
        for text in ["![[a.png]]", "![[b.pdf#page=2]]", "![[c.mp3]]", "![](d.mp4)", "![x](https://e.org/f)"] {
            assert_eq!(parts(text), [(text, Kind::Picture)]);
        }
    }

    #[test]
    fn links_to_blocks_hide_the_name() {
        let label = |text: &str| {
            let part = Note::of(text, true).parts.swap_remove(0);
            if let Kind::Link { label, .. } = part.kind { text[label].to_owned() } else { panic!("no link: {text}") }
        };
        assert_eq!(label("[[Note#^a1]]"), "Note");
        assert_eq!(label("[[#^a1]]"), "^a1");
        assert_eq!(label("[[Note#^a1|here]]"), "here");
        assert_eq!(label("[[#Part]]"), "#Part");
    }

    #[test]
    fn escaped_signs_are_found() {
        assert_eq!(parts(r"a \*b\* c"), [(r"\*", Kind::Escape), (r"\*", Kind::Escape)]);
    }

    /// The page and the editor have to agree on that (Swift: MarkdownHTMLRenderingTests.swift).
    #[test]
    fn every_sign_can_be_escaped() {
        let signs = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
        let text: String = signs.chars().map(|sign| format!("a \\{sign} ")).collect();
        let found = parts(&text);
        assert_eq!(found.len(), signs.len(), "{found:?}");
        assert!(found.iter().all(|(_, kind)| *kind == Kind::Escape), "{found:?}");
        assert_eq!(parts(r"\a \1 \é"), []);

        let formulas = |text| {
            let is_formula = |(_, kind): &(&str, Kind)| matches!(kind, Kind::Formula { .. });
            parts(text).into_iter().filter(is_formula).map(|part| part.0.to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(parts(r"cost \$5 to 10\$"), [(r"\$", Kind::Escape), (r"\$", Kind::Escape)]);
        assert_eq!(formulas(r"$\$5$, \$6, $x+1$, \\$y$"), [r"$\$5$", "$x+1$", "$y$"]);
        assert_eq!(parts(r"\`plain\` and `code\`").last().unwrap().0, r"`code\`");
    }

    #[test]
    fn formulas_and_pictures_are_one_part() {
        let text = "$x_1$ and $$y$$ ![a *b*](c.png) ![[d.pdf#page=2]]";
        let formula = |is_display| Kind::Formula { is_display };
        assert_eq!(
            parts(text),
            [
                ("$x_1$", formula(false)),
                ("$$y$$", formula(true)),
                ("![a *b*](c.png)", Kind::Picture),
                ("![[d.pdf#page=2]]", Kind::Picture),
            ]
        );
    }
}
