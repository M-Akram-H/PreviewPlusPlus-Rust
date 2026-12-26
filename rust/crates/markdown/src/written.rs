//! The links of a note exactly as they are written, for changing where they lead.

use crate::{resolver::is_external, syntax::options};
use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};
use std::ops::Range;

/// A link or embedded file inside the workspace. All places are bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenLink {
    /// Where it leads, anchor included. Markdown links are percent-encoded, wikilinks are not.
    pub target: String,
    pub wiki: bool,
    /// `![[chart.png]]` or `![Chart](chart.png)`
    pub embed: bool,
    pub range: Range<usize>,
    /// Where the target is written, without brackets, label and title. `None` if that is somewhere else in the note.
    pub place: Option<Range<usize>>,
    /// `[plan](<Old Plan.md>)`
    pub is_angled: bool,
}

/// In the order in which they begin. What readers do not see as a link is left out: code, formulas, HTML.
pub fn written_links(text: &str) -> Vec<WrittenLink> {
    let mut links: Vec<WrittenLink> = Vec::new();
    // Those that have not ended yet, and where the last thing in their label does.
    let mut open: Vec<(usize, usize)> = Vec::new();
    for (event, range) in Parser::new_ext(text, options()).into_offset_iter() {
        match event {
            Event::Start(
                ref tag @ (Tag::Link { link_type, ref dest_url, .. } | Tag::Image { link_type, ref dest_url, .. }),
            ) => {
                open.push((links.len(), range.start + 1));
                links.push(WrittenLink {
                    target: dest_url.to_string(),
                    wiki: matches!(link_type, LinkType::WikiLink { .. }),
                    embed: matches!(tag, Tag::Image { .. }),
                    range,
                    place: matches!(link_type, LinkType::Inline).then_some(0..0),
                    is_angled: false,
                });
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                let Some((index, label_end)) = open.pop() else { continue };
                let link = &mut links[index];
                if link.wiki {
                    let place = wiki_target(text, link);
                    link.target = text[place.clone()].to_owned();
                    link.place = Some(place);
                } else if link.place.is_some() {
                    (link.place, link.is_angled) = destination(text, label_end..link.range.end);
                }
                if let Some((_, outer)) = open.last_mut() {
                    *outer = range.end;
                }
            }
            _ => {
                if let Some((_, label_end)) = open.last_mut() {
                    *label_end = range.end.max(*label_end);
                }
            }
        }
    }
    links.retain(|link| {
        !is_external(&link.target) && !link.target.starts_with('#') && !link.target.starts_with("data:")
    });
    links
}

/// `Note#Part` in `[[Note#Part|label]]`. In a table, the sign in the middle is written `\|`.
fn wiki_target(text: &str, link: &WrittenLink) -> Range<usize> {
    let start = link.range.start + if link.embed { 3 } else { 2 };
    let inner = &text[start..link.range.end - 2];
    let target = inner.split('|').next().unwrap_or(inner);
    let target = if target.len() < inner.len() { target.strip_suffix('\\').unwrap_or(target) } else { target };
    start..start + target.len()
}

/// `path` in `[label](path "title")`. `range` begins in the label, behind everything in it that could look the same.
fn destination(text: &str, range: Range<usize>) -> (Option<Range<usize>>, bool) {
    let Some(bracket) = text[range.clone()].find("](") else { return (None, false) };
    let inner = range.start + bracket + 2..range.end - 1;
    let written = text[inner.clone()].trim_start();
    let start = inner.end - written.len();
    if let Some(written) = written.strip_prefix('<') {
        let mut is_escaped = false;
        let end = written.find(|char| {
            let is_end = char == '>' && !is_escaped;
            is_escaped = char == '\\' && !is_escaped;
            is_end
        });
        return (end.map(|end| start + 1..start + 1 + end), true);
    }
    let end = written.find(char::is_whitespace).unwrap_or(written.len());
    (Some(start..start + end), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(text: &str) -> Vec<&str> {
        written_links(text).into_iter().map(|link| link.place.map_or("elsewhere", |place| &text[place])).collect()
    }

    #[test]
    fn finds_where_a_target_is_written() {
        assert_eq!(places("[[A]] [[A#b|c]] ![[p.png|300]]"), ["A", "A#b", "p.png"]);
        assert_eq!(places("[a](b.md) [a](<b c.md#d>) ![a](b%20c.png)"), ["b.md", "b c.md#d", "b%20c.png"]);
        assert_eq!(places("[a](b.md \"t (x)\") [a]( b.md ) [](c(1).md)"), ["b.md", "b.md", "c(1).md"]);
        assert_eq!(places("[a](<b\\>c.md>) [x](https://x.org) [y](#top)"), ["b\\>c.md"]);
        assert_eq!(places("[a]\n\n[a]: b.md"), ["elsewhere"]);
    }

    #[test]
    fn a_label_can_look_like_a_link() {
        assert_eq!(places("[![a](b.png)](c.md)"), ["c.md", "b.png"]);
        assert_eq!(places("[`](x.md)`](c.md) [a \\](x) b](c.md)"), ["c.md", "c.md"]);
    }

    #[test]
    fn tables_escape_the_bar() {
        assert_eq!(places("| a | b |\n|---|---|\n| [[Old\\|label]] | [[Old#Top\\|x]] |"), ["Old", "Old#Top"]);
        assert_eq!(places("[[a\\b\\|c]]"), ["a\\b"]);
    }

    #[test]
    fn only_what_readers_see_as_a_link_counts() {
        for code in [
            "`[[Old]]`",
            "\\[[Old]]",
            "> ```\n> [[Old]]\n> ```",
            "- ```\n  [[Old]]\n  ```",
            "1. a\n\n   ```\n   [[Old]]\n   ```",
            "$$\n[[Old]]\n$$",
            "<pre>\n[[Old]]\n</pre>",
            "    [[Old]]",
            "\t[[Old]]",
            "# Title\n    [[Old]]",
            "- a\n\n      [[Old]]",
            "- a\n## Usage\n\n    [[Old]]",
            "- a\n\n```\ncode\n```\n\n    [[Old]]",
            "Text\n\n* * *\n\n    [[Old]]",
            "- a\n---\n\n    [[Old]]",
            "---\ntags:\n  - x\n---\n\n    [[Old]]",
            "---\n    [[Old]]",
        ] {
            assert_eq!(places(&format!("{code}\n\nAfter [[New]]")), ["New"], "{code}");
        }
        for text in [
            "- a\n    - [[Old]]",
            "- a\n\n    - [[Old]]",
            "1. a\n    [[Old]]",
            "- a\n\n    [[Old]]",
            "- [ ] a\n    - [ ] [[Old]]",
            "text\n    [[Old]]",
            "```sh\n$$\n```\n\n[[Old]]\n\n$$\nx\n$$",
            "- ``` starts code\n- b\n\n[[Old]]",
            "- ~~~done~~~ item\n\n[[Old]]",
            "> - a\n>     - [[Old]]",
        ] {
            assert_eq!(places(text), ["Old"], "{text}");
        }
        assert_eq!(places("- a\n\t- [[Old]]\n\t\t- [[Old]]").len(), 2);
        assert_eq!(places("- a\n    - b\n\n    [[Old]] one\n\n    [[Old]] two").len(), 2);
    }
}
