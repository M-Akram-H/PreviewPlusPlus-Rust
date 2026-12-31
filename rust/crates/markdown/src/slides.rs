//! A note as slides. `---` between blank lines starts the next one, as in Obsidian. A note without any gets a slide for
//! each heading of its top two levels.
//!
//! Swift: MarkdownSlides.swift

use crate::readable::without_hidden;

/// The Markdown of every slide.
pub fn slides(text: &str) -> Vec<String> {
    let text = without_hidden(text).replace("\r\n", "\n").replace('\r', "\n");
    let mut cut = Cut::default();
    without_properties(&text).lines().for_each(|line| cut.add(line));

    let parts = if cut.by_rules.len() > 1 { cut.by_rules } else { cut.by_headings };
    let slides = parts.into_iter().map(|part| part.join("\n").trim_matches('\n').to_owned());
    let with_ends = slides.filter(|slide| !slide.trim().is_empty()).map(|slide| {
        let lower = slide.to_lowercase();
        let used = cut.ends.iter().filter(|(name, _)| lower.contains(name.as_str())).map(|(_, line)| *line);
        let used = used.collect::<Vec<_>>().join("\n");
        if used.is_empty() { slide } else { format!("{slide}\n\n{used}") }
    });
    with_ends.collect()
}

/// The note without what stands between two `---` at its top.
fn without_properties(text: &str) -> &str {
    let Some((first, rest)) = text.split_once('\n').filter(|(first, _)| first.trim() == "---") else { return text };
    let mut start = first.len() + 1;
    for line in rest.split_inclusive('\n') {
        start += line.len();
        if line.trim() == "---" {
            return &text[start..];
        }
    }
    text
}

/// What the lines so far have opened.
#[derive(Default)]
enum Inside {
    #[default]
    Text,
    Math,
    /// Code, up to a line of at least so many of these signs.
    Code(char, usize),
}

struct Cut<'a> {
    by_rules: Vec<Vec<&'a str>>,
    by_headings: Vec<Vec<&'a str>>,
    /// Footnotes and the addresses of links, with the name that uses them. They often stand at the end of the note, away
    /// from the slide they are for.
    ends: Vec<(String, &'a str)>,
    inside: Inside,
}

impl Default for Cut<'_> {
    fn default() -> Self {
        let (by_rules, by_headings) = (vec![Vec::new()], vec![Vec::new()]);
        Self { by_rules, by_headings, ends: Vec::new(), inside: Inside::Text }
    }
}

impl<'a> Cut<'a> {
    fn add(&mut self, line: &'a str) {
        let text = line.trim();
        if self.is_text(line, text) {
            // Without a blank line above, `---` makes a heading of that line.
            let is_alone = self.by_rules.last().and_then(|part| part.last()).is_none_or(|line| line.trim().is_empty());
            if is_alone && text.len() >= 3 && text.chars().all(|sign| sign == '-') {
                return self.by_rules.push(Vec::new());
            }
            let name_ends = text.find(']').filter(|end| *end > 1 && text.starts_with('['));
            if let Some(end) = name_ends.filter(|end| text[end + 1..].starts_with(':')) {
                return self.ends.push((text[..=end].to_lowercase(), line));
            }
            if text.starts_with("# ") || text.starts_with("## ") {
                self.by_headings.push(Vec::new());
            }
        }
        for parts in [&mut self.by_rules, &mut self.by_headings] {
            parts.last_mut().expect("there is always one").push(line);
        }
    }

    /// Whether signs mean something in this line. In code and formulas they do not.
    fn is_text(&mut self, line: &str, text: &str) -> bool {
        let sign = text.chars().next().filter(|sign| matches!(sign, '`' | '~'));
        let length = sign.map_or(0, |sign| text.chars().take_while(|other| *other == sign).count());
        match self.inside {
            Inside::Code(open, least) => {
                if sign == Some(open) && length >= least && text.chars().all(|sign| sign == open) {
                    self.inside = Inside::Text;
                }
            }
            _ if length >= 3 => self.inside = Inside::Code(sign.unwrap_or('`'), length),
            Inside::Math => {
                if text.ends_with("$$") {
                    self.inside = Inside::Text;
                }
            }
            Inside::Text => match text.strip_prefix("$$") {
                Some(rest) if rest.is_empty() || !rest.contains("$$") => self.inside = Inside::Math,
                Some(_) => {}
                None => return !line.starts_with("    ") && !line.starts_with('\t'),
            },
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_split_slides_but_headings_underlined_with_dashes_do_not() {
        let note = "---\ntitle: Talk\n---\n# One\n\n---\n\nTitle\n---\ntext\n\n---\n\n---\n\nLast";
        assert_eq!(slides(note), ["# One", "Title\n---\ntext", "Last"]);
        assert_eq!(slides(&note.replace('\n', "\r\n")).len(), 3);
    }

    #[test]
    fn code_math_and_comments_are_left_whole() {
        let code = "```yaml\n\n---\n# not a heading\n```";
        assert_eq!(slides(&format!("{code}\n\n---\n\nNext")), [code, "Next"]);
        assert_eq!(slides("$$\na\n\n---\n$$\n\n---\n\nNext").len(), 2);
        assert_eq!(slides("$$a$$\n\n---\n\nNext").len(), 2);
        assert!(!slides("Shown %%my speaker notes%%\n\n---\n\nNext")[0].contains("speaker"));
    }

    #[test]
    fn headings_make_slides_without_rules() {
        assert_eq!(slides("Intro\n\n# A\n\n### Part\n\n## B"), ["Intro", "# A\n\n### Part", "## B"]);
        assert_eq!(slides("Only text"), ["Only text"]);
        assert!(slides(" \n\n").is_empty());
    }

    #[test]
    fn each_slide_keeps_the_footnotes_and_addresses_it_uses() {
        let note = "One[^a]\n\n---\n\n[Site][S]\n\n---\n\nThree\n\n[^a]: Note\n[s]: https://example.com";
        assert_eq!(slides(note), ["One[^a]\n\n[^a]: Note", "[Site][S]\n\n[s]: https://example.com", "Three"]);
    }
}
