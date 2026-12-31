//! Bookmarked pages (Swift: PDFBookmarkTests.swift).

use crate::support::{document, edited, page_texts, plain};
use lopdf::{Dictionary, dictionary, text_string};
use model::{
    highlights::HighlightKind,
    pdf::{OutlineItem, PageStyle, PdfEdit},
};
use pdf::PdfFile;

const fn mark(page: usize, is_on: bool) -> PdfEdit {
    PdfEdit::Bookmark { page, is_on }
}

fn pages(file: &PdfFile) -> Vec<usize> {
    file.bookmarks().iter().map(|bookmark| bookmark.page).collect()
}

fn titles(items: &[OutlineItem]) -> Vec<&str> {
    items.iter().map(|item| item.title.as_str()).collect()
}

/// A file with a chapter that starts on its third page.
fn with_contents() -> PdfFile {
    let file = document(&["", "", "Chapter", "", ""], Dictionary::new);
    let mut document = lopdf::Document::load_mem(file.bytes()).unwrap();
    let third = document.page_iter().nth(2).unwrap();
    let root = document.new_object_id();
    let chapter = document.add_object(dictionary! {
        "Title" => text_string("Chapter"),
        "Parent" => root,
        "Dest" => vec![third.into(), "Fit".into()],
    });
    let contents = dictionary! { "Type" => "Outlines", "First" => chapter, "Last" => chapter, "Count" => 1 };
    document.set_object(root, contents);
    document.catalog_mut().unwrap().set("Outlines", root);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    crate::support::open(bytes)
}

#[test]
fn bookmarks_are_in_the_file_beside_its_contents() {
    let file = [3, 1].into_iter().fold(with_contents(), |file, page| edited(&file, mark(page, true)));
    assert_eq!(pages(&file), [1, 3]);
    assert_eq!(titles(&file.bookmarks()), ["Page 2", "Page 4"]);
    let outline = file.outline();
    assert_eq!(titles(&outline), ["Chapter", "Bookmarks", "Page 2", "Page 4"]);
    assert_eq!(
        outline.iter().map(|item| (item.page, item.level)).collect::<Vec<_>>(),
        [(2, 0), (1, 0), (1, 1), (3, 1)]
    );
    let listed = file.highlights().unwrap();
    assert!(listed.iter().all(|highlight| highlight.kind == HighlightKind::Bookmark) && listed.len() == 2);
    assert!(file.annotations().unwrap().is_empty());
}

#[test]
fn no_empty_heading_stays_behind() {
    let file = edited(&edited(&with_contents(), mark(3, true)), mark(3, true));
    assert_eq!(pages(&file), [3], "once is enough");
    let file = edited(&file, mark(3, false));
    assert_eq!(titles(&file.outline()), ["Chapter"]);
    assert!(edited(&file, mark(0, false)).bookmarks().is_empty());
}

#[test]
fn bookmarks_follow_their_pages() {
    let file = edited(&with_contents(), mark(2, true));
    let moved = edited(&file, PdfEdit::MovePage { from: 2, to: 0 });
    assert_eq!(pages(&moved), [0]);
    assert_eq!(moved.outline()[0].page, 0, "so do the book's own contents");
    let more = edited(&moved, PdfEdit::InsertPage { at: 0, style: PageStyle::Blank });
    assert_eq!(pages(&more), [1]);
    let gone = edited(&more, PdfEdit::DeletePages { pages: vec![1] });
    assert_eq!(pages(&gone), [] as [usize; 0]);
}

#[test]
fn the_first_words_of_a_page_name_its_bookmark() {
    let long = "All the words that somebody has written on the very first line of a page";
    let file = plain(&["12", "On herons", long]);
    let file = [0, 1, 2].into_iter().fold(file, |file, page| edited(&file, mark(page, true)));
    let titles = file.bookmarks().into_iter().map(|bookmark| bookmark.title).collect::<Vec<_>>();
    assert_eq!(titles[..2], ["Page 1", "On herons"]);
    assert_eq!(titles[2].chars().count(), 61, "{}", titles[2]);
    assert!(titles[2].ends_with('…') && page_texts(&file)[2] == long);
}
