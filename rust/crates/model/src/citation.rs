//! Quotes that remember where they come from (Swift: WorkspaceSessionController+Sources.swift).

use crate::{
    book::BookMatch,
    file::{file_name, is_absolute},
    search::Place,
    workspace::Workspace,
};

impl Place {
    /// The end of a link that leads there: "page=3". Counted from one, like everything people read.
    pub fn anchor(self) -> String {
        match self {
            Self::Page(n) => format!("page={}", n + 1),
            Self::Chapter(n) => format!("chapter={}", n + 1),
            Self::Line(n) => format!("line={}", n + 1),
        }
    }

    /// Other parameters may stand next to it, as in "page=3&height=500".
    pub fn from_anchor(anchor: &str) -> Option<Self> {
        anchor.split('&').find_map(Self::from_parameter)
    }

    fn from_parameter(parameter: &str) -> Option<Self> {
        let (key, number) = parameter.split_once('=')?;
        let index = number.parse::<usize>().ok()?.checked_sub(1)?;
        match key {
            "page" => Some(Self::Page(index)),
            "chapter" => Some(Self::Chapter(index)),
            "line" => Some(Self::Line(index)),
            _ => None,
        }
    }
}

impl BookMatch {
    /// The end of a link that leads to these words: "chapter=3&match=2&text=once%20upon". The words
    /// come last, so an `&` in them is never read as another parameter.
    pub fn anchor(&self) -> String {
        let nth = if self.nth > 0 { format!("&match={}", self.nth + 1) } else { String::new() };
        format!("{}{nth}&text={}", Place::Chapter(self.chapter).anchor(), encode(&self.words, b"-._~"))
    }

    /// Reads it once it is decoded. Without words, it is only a link to the chapter.
    pub fn from_anchor(anchor: &str) -> Option<Self> {
        let (parameters, words) = anchor.split_once("&text=")?;
        let mut parameters = parameters.split('&');
        let Place::Chapter(chapter) = Place::from_parameter(parameters.next()?)? else { return None };
        let nth =
            parameters.find_map(|parameter| parameter.strip_prefix("match=")?.parse::<usize>().ok()?.checked_sub(1));
        let is_known = !words.trim().is_empty();
        is_known.then(|| Self { chapter, words: words.to_owned(), nth: nth.unwrap_or(0) })
    }
}

/// A file as a quote names it, and as the notes of a place can link to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitedFile {
    name: String,
    /// `/Week 1/Rings.pdf`. There is none if the notes cannot reach the file.
    link: Option<String>,
}

impl CitedFile {
    /// `path` is as `place` knows the file. `is_own` tells whether there is a file at some path in its folder.
    pub fn new(place: Option<&Workspace>, path: &str, is_own: impl Fn(&str) -> bool) -> Self {
        let link = match place.filter(|place| place.has_folder()) {
            Some(place) => match place.pods.iter().find_map(|pod| pod.path_of(path)) {
                // The link would open the workspace's own file.
                Some(path) => (!is_own(&path)).then(|| format!("/{path}")),
                None => (!is_absolute(path)).then(|| format!("/{path}")),
            },
            // Without a folder, the file next to the note is all that it can mean.
            None => Some(file_name(path).to_owned()),
        };
        Self { name: file_name(path).replace('[', "(").replace(']', ")"), link }
    }

    pub const fn has_link(&self) -> bool {
        self.link.is_some()
    }
}

/// Where a quote comes from.
#[derive(Clone, Debug)]
pub struct Source<'a> {
    file: &'a CitedFile,
    place: Option<Place>,
    anchor: Option<String>,
    chapter: Option<&'a str>,
}

impl<'a> Source<'a> {
    pub fn new(file: &'a CitedFile, place: Option<Place>) -> Self {
        Self { file, place, anchor: place.map(Place::anchor), chapter: None }
    }

    /// Words in a book. The link leads to the passage and not only to its chapter.
    pub fn passage(file: &'a CitedFile, passage: &BookMatch) -> Self {
        Self { anchor: Some(passage.anchor()), ..Self::new(file, Some(Place::Chapter(passage.chapter))) }
    }

    /// The book's own name for the chapter takes the place of its number, because books count from their first chapter
    /// and not from the cover.
    pub fn in_chapter(self, name: Option<&'a str>) -> Self {
        Self { chapter: name, ..self }
    }

    /// `text` as a quote in Markdown, with a link back to its source below.
    pub fn quote(&self, text: &str) -> String {
        let citation = self.citation();
        let text = text.trim();
        if text.is_empty() {
            return citation;
        }
        format!("> {}\n\n{citation}", text.lines().collect::<Vec<_>>().join("\n> "))
    }

    fn citation(&self) -> String {
        let CitedFile { name, link } = self.file;
        let label = match self.place {
            None => String::new(),
            Some(Place::Page(n)) => format!(" · p. {}", n + 1),
            Some(Place::Chapter(n)) => match self.chapter.and_then(chapter_label) {
                Some(name) => format!(" · {name}"),
                None => format!(" · ch. {}", n + 1),
            },
            Some(Place::Line(n)) => format!(" · line {}", n + 1),
        };
        let Some(link) = link else { return format!("{name}{label}") };
        let anchor = self.anchor.as_ref().map_or_else(String::new, |anchor| format!("#{anchor}"));
        format!("[{name}{label}]({}{anchor})", encode(link, b"/-._~"))
    }
}

/// The name of a chapter, ready for the text of a link. There is none if the name says nothing.
fn chapter_label(name: &str) -> Option<String> {
    const LONGEST: usize = 120;
    let words = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if !words.contains(char::is_alphanumeric) {
        return None;
    }
    let mut label = if words.contains(char::is_alphabetic) { String::new() } else { "ch. ".to_owned() };
    let mut short = words.as_str();
    if let Some((end, _)) = words.char_indices().nth(LONGEST - 1).filter(|_| words.chars().count() > LONGEST) {
        // Chinese and Japanese names have no spaces to end on.
        let space = words[..end].rfind(' ').filter(|space| words[..*space].chars().count() > LONGEST / 2);
        short = &words[..space.unwrap_or(end)];
    }
    for char in short.chars() {
        match char {
            '[' => label.push('('),
            ']' => label.push(')'),
            // Two of them make code out of the link, even with a backslash.
            '`' => label.push('\''),
            '\\' | '*' | '_' | '#' => label.extend(['\\', char]),
            _ => label.push(char),
        }
    }
    if short.len() < words.len() {
        label.push('…');
    }
    Some(label)
}

/// Everything a Markdown link could trip over becomes `%XX`, except for letters, digits and `plain`.
fn encode(text: &str, plain: &[u8]) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || plain.contains(&byte) {
            encoded.push(byte.into());
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pod::Pod, workspace::WorkspaceColor};

    fn cited(path: &str) -> CitedFile {
        CitedFile::new(Some(&Workspace::folder("Algebra", "/study", WorkspaceColor::Sage)), path, |_| false)
    }

    #[test]
    fn links_lead_only_where_notes_can_go() {
        let mut study = Workspace::folder("Algebra", "/study", WorkspaceColor::Sage);
        study.pods.push(Pod { name: "Books".into(), folder: "/library".into() });
        let link = |place: Option<&Workspace>, path: &str, is_taken: bool| {
            let file = CitedFile::new(place, path, |own| is_taken && own == "Books/a b.pdf");
            Source::new(&file, Some(Place::Page(1))).quote("")
        };
        assert_eq!(link(Some(&study), "/library/a b.pdf", false), "[a b.pdf · p. 2](/Books/a%20b.pdf#page=2)");
        assert_eq!(link(Some(&study), "/library/a b.pdf", true), "a b.pdf · p. 2", "that is another file");
        assert_eq!(link(Some(&study), "/elsewhere/a.pdf", false), "a.pdf · p. 2");
        let solo = Workspace::solo(String::new(), Vec::new());
        assert_eq!(link(Some(&solo), "/elsewhere/a.pdf", false), "[a.pdf · p. 2](a.pdf#page=2)");
        assert_eq!(link(None, "/elsewhere/a.pdf", false), "[a.pdf · p. 2](a.pdf#page=2)");
    }

    #[test]
    fn quotes_lead_back_to_their_source() {
        assert_eq!(
            Source::new(&cited("Week 1/Rings [a].pdf"), Some(Place::Page(0))).quote("Two\nlines \n"),
            "> Two\n> lines\n\n[Rings (a).pdf · p. 1](/Week%201/Rings%20%5Ba%5D.pdf#page=1)"
        );
        assert_eq!(Source::new(&cited("a.md"), None).quote(""), "[a.md](/a.md)");
    }

    #[test]
    fn anchors_go_both_ways() {
        for place in [Place::Page(2), Place::Chapter(0), Place::Line(7)] {
            assert_eq!(Place::from_anchor(&place.anchor()), Some(place));
        }
        assert_eq!(Place::from_anchor("page=0"), None);
        assert_eq!(Place::from_anchor("introduction"), None);
    }

    #[test]
    fn a_quote_from_a_book_leads_to_its_passage() {
        let mut passage = BookMatch { chapter: 1, words: "Another line".into(), nth: 0 };
        assert_eq!(
            Source::passage(&cited("A Book.epub"), &passage).quote("Another line\n"),
            "> Another line\n\n[A Book.epub · ch. 2](/A%20Book.epub#chapter=2&text=Another%20line)"
        );
        (passage.words, passage.nth) = ("100% (sure) & 他".into(), 2);
        assert_eq!(passage.anchor(), "chapter=2&match=3&text=100%25%20%28sure%29%20%26%20%E4%BB%96");
    }

    /// Swift: SourceLinkTests.swift
    #[test]
    fn a_quote_names_the_chapter_like_the_book_does() {
        let place = Some(Place::Chapter(3));
        let label = |name: &str| {
            let citation = Source::new(&cited("B.epub"), place).in_chapter(Some(name)).quote("");
            citation.strip_prefix("[B.epub · ").unwrap().strip_suffix("](/B.epub#chapter=4)").unwrap().to_owned()
        };
        assert_eq!(label("Chapter 1:\n  Start"), "Chapter 1: Start");
        assert_eq!(label("II. [Draft] `a` *b* c_d #1 \\"), r"II. (Draft) 'a' \*b\* c\_d \#1 \\");
        assert_eq!(label("12"), "ch. 12");
        assert_eq!(label("* * *"), "ch. 4", "that is no name");
        assert_eq!(label(" "), "ch. 4");
        assert_eq!(label(&"word ".repeat(30)), format!("{}…", ["word"; 23].join(" ")));
        assert_eq!(label(&"字".repeat(121)), format!("{}…", "字".repeat(119)));
        assert_eq!(label(&"字".repeat(120)), "字".repeat(120));
        assert_eq!(
            Source::new(&cited("a.pdf"), Some(Place::Page(0))).in_chapter(Some("x")).quote(""),
            "[a.pdf · p. 1](/a.pdf#page=1)"
        );
    }

    #[test]
    fn a_link_to_a_passage_can_say_anything() {
        let read = |anchor| BookMatch::from_anchor(anchor).map(|passage| (passage.chapter, passage.words, passage.nth));
        assert_eq!(read("chapter=3&match=2&text=once upon"), Some((2, "once upon".into(), 1)));
        assert_eq!(read("chapter=3&text=a & b&match=9&text=c"), Some((2, "a & b&match=9&text=c".into(), 0)));
        assert_eq!(read("chapter=3&match=0&text=a"), Some((2, "a".into(), 0)));
        for other in ["chapter=3", "chapter=3&text= ", "chapter=0&text=a", "page=3&text=a", "match=1&chapter=3&text=a"]
        {
            assert_eq!(read(other), None, "{other}");
        }
        // A link without words still opens the chapter.
        assert_eq!(Place::from_anchor("chapter=3&text= "), Some(Place::Chapter(2)));
    }
}
