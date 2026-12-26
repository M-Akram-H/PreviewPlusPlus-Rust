//! Chapter titles, from either generation of table of contents.
//!
//! Swift: EPUBTableOfContentsParsers.swift

use crate::{
    archive::resolve,
    xml::{Node, attribute, walk},
};
use std::collections::{HashMap, HashSet};

/// What a table of contents says about the files of a book.
#[derive(Default)]
pub struct Contents {
    /// The first entry for each file, from any list in the contents.
    titles: HashMap<String, String>,
    /// The first chapter in each file, and how deep in the table it stands.
    chapters: HashMap<String, (String, usize)>,
    /// These hold several chapters.
    shared: HashSet<String>,
}

impl Contents {
    /// What to call a file in a list of chapters.
    pub fn title(&self, file: &str) -> Option<&String> {
        self.titles.get(file)
    }

    /// The book's own name for the chapter in a file. There is none if the file holds several of them, because the
    /// first name could be that of the wrong one.
    pub fn chapter(&self, file: &str) -> Option<&String> {
        let (title, _) = self.chapters.get(file)?;
        (!self.shared.contains(file)).then_some(title)
    }

    /// `level` is how deep the entry stands. Entries of other lists, such as the page numbers, have none.
    fn add(&mut self, file: String, title: String, level: Option<usize>) {
        if let Some(level) = level {
            match self.chapters.get(&file) {
                None => drop(self.chapters.insert(file.clone(), (title.clone(), level))),
                // What stands deeper is a section of the same chapter.
                Some((first, depth)) if level <= *depth && title != *first => drop(self.shared.insert(file.clone())),
                Some(_) => {}
            }
        }
        self.titles.entry(file).or_insert(title);
    }
}

/// `path` is where the table of contents itself is stored.
pub fn read(bytes: &[u8], path: &str) -> Contents {
    let mut contents = Contents::default();
    let mut add = |href: &str, label: &str, level: Option<usize>| {
        let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
        if let (Some(file), false) = (resolve(path, href), label.is_empty()) {
            contents.add(file, label, level);
        }
    };
    let mut label = String::new();
    let mut link: Option<String> = None;
    let mut level = 0usize;
    // Whether this list of a page with several is the table of contents.
    let mut is_table = false;
    walk(bytes, |node| match node {
        // EPUB 3: <nav epub:type="toc"><ol><li><a href="ch1.xhtml">Title</a>
        Node::Open { name, attributes } if name == "nav" => {
            let kind = attribute(&attributes, "type").unwrap_or_default();
            (is_table, level) = (kind.split_whitespace().any(|one| one == "toc"), 0);
        }
        Node::Close { name } if name == "nav" => is_table = false,
        Node::Open { name, .. } if name == "ol" => level += 1,
        Node::Close { name } if name == "ol" => level = level.saturating_sub(1),
        Node::Open { name, attributes } if name == "a" => {
            link = attribute(&attributes, "href").map(str::to_owned);
            label.clear();
        }
        Node::Close { name } if name == "a" => {
            if let Some(href) = link.take() {
                add(&href, &label, is_table.then_some(level));
            }
        }
        // EPUB 2: <navPoint><navLabel><text>Title</text></navLabel><content src="ch1.xhtml"/>
        Node::Open { name, .. } if name == "navpoint" => level += 1,
        Node::Close { name } if name == "navpoint" => level = level.saturating_sub(1),
        Node::Open { name, .. } if name == "navlabel" => label.clear(),
        Node::Open { name, attributes } if name == "content" => {
            if let Some(href) = attribute(&attributes, "src") {
                add(href, &label, (level > 0).then_some(level));
            }
        }
        Node::Text(part) => label.push_str(&part),
        _ => {}
    });
    contents
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quote names a chapter by this, so a name that might belong to another chapter must not be used.
    #[test]
    fn a_page_of_contents_names_files_with_one_chapter() {
        let contents = read(
            br##"<html xmlns:epub="http://www.idpf.org/2007/ops"><body>
            <nav epub:type="page-list"><ol><li><a href="one.xhtml#p3">iii</a></li><li><a href="five.xhtml#p9">9</a></li></ol></nav>
            <nav epub:type="toc"><ol>
              <li><a href="one.xhtml">Chapter 1: <i>Start</i></a><ol>
                <li><a href="one.xhtml#a">A section</a></li><li><a href="one.xhtml#b">Another section</a></li>
              </ol></li>
              <li><a href="two.xhtml#two">Chapter 2</a></li>
              <li><a href="two.xhtml#three">Chapter 3</a></li>
              <li><a href="four%20b.xhtml">Chapter 4</a></li>
              <li><a href="four%20b.xhtml#top">Chapter 4</a></li>
            </ol></nav>
            <nav epub:type="landmarks"><ol><li><a href="one.xhtml">Start reading</a></li></ol></nav></body></html>"##,
            "nav.xhtml",
        );
        let chapter = |file| contents.chapter(file).map(String::as_str);
        assert_eq!(chapter("one.xhtml"), Some("Chapter 1: Start"));
        assert_eq!(chapter("two.xhtml"), None, "it could be either chapter");
        assert_eq!(chapter("four b.xhtml"), Some("Chapter 4"), "listed twice under one name");
        assert_eq!(chapter("five.xhtml"), None, "a page number");
        assert_eq!(contents.title("two.xhtml").unwrap(), "Chapter 2", "lists of chapters keep their titles");
        assert_eq!(contents.title("five.xhtml").unwrap(), "9");
    }

    #[test]
    fn older_contents_do_the_same() {
        let point = |title: &str, file: &str, inside: &str| {
            format!("<navPoint><navLabel><text>{title}</text></navLabel><content src=\"{file}\"/>{inside}</navPoint>")
        };
        let section = point("A section", "one.xhtml#a", "");
        let points = [
            point("Part One", "part.xhtml", &point("Chapter 1", "one.xhtml", &section)),
            point("Map", "map.xhtml", "") + &point("Timeline", "map.xhtml#time", ""),
            point("Part Two", "both.xhtml", &point("Chapter 2", "both.xhtml#two", "")),
            point("The end of chapter 2", "late.xhtml", "") + &point("Chapter 3", "late.xhtml#three", ""),
        ];
        let pages = "<pageList><pageTarget><navLabel><text>12</text></navLabel><content src=\"five.xhtml\"/></pageTarget></pageList>";
        let book =
            format!("<ncx><docTitle><text>A Book</text></docTitle><navMap>{}</navMap>{pages}</ncx>", points.concat());
        let contents = read(book.as_bytes(), "toc.ncx");
        for (file, name) in [
            ("part.xhtml", Some("Part One")),
            ("one.xhtml", Some("Chapter 1")),
            ("map.xhtml", None),
            ("both.xhtml", Some("Part Two")),
            ("late.xhtml", None),
            ("five.xhtml", None),
            ("unlisted.xhtml", None),
        ] {
            assert_eq!(contents.chapter(file).map(String::as_str), name, "{file}");
        }
    }
}
