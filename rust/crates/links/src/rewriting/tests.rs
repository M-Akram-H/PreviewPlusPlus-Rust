//! Swift: WorkspaceLinkRewriterTests.swift

use super::*;
use library::Folder;
use std::fs;

struct Case {
    _temp: tempfile::TempDir,
    index: Index,
    moves: Moves,
}

impl Case {
    /// Makes the files, `note` with `text`, and moves them.
    fn new(text: &str, note: &str, files: &[&str], moves: &[(&str, &str)]) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = temp.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        files.iter().for_each(|file| write(file, "# A document\n"));
        write(note, text);
        for (from, to) in moves {
            let to = temp.path().join(to);
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::rename(temp.path().join(from), to).unwrap();
        }
        let mut index = Index::default();
        index.refresh(&Folder::open(temp.path()).unwrap()).unwrap();
        Self { _temp: temp, index, moves: moves.iter().copied().collect() }
    }

    fn rewrite(&self, text: &str, note: &str) -> Option<Rewritten> {
        let rewriter = Rewriter::new(&self.index, &self.moves);
        let result = rewriter.rewrite(text, note);
        if result.as_ref().is_some_and(|result| result.updated > 0) {
            assert!(rewriter.notes().contains(&note.to_owned()), "the look at the names must not miss a note");
        }
        result
    }
}

/// What becomes of `text` in `note`, which is then at `now`.
fn rewritten_in(text: &str, note: &str, now: &str, files: &[&str], moves: &[(&str, &str)]) -> String {
    let result = Case::new(text, note, files, moves).rewrite(text, now);
    assert_eq!(result.as_ref().map_or(0, |result| result.broken), 0, "every link should have a working replacement");
    result.map_or(text.to_owned(), |result| result.text)
}

fn rewritten(text: &str, files: &[&str], moves: &[(&str, &str)]) -> String {
    rewritten_in(text, "Home.md", "Home.md", files, moves)
}

#[test]
fn a_renamed_note_keeps_the_way_each_link_was_typed() {
    let cases = [
        ("[[Old Plan]]", "[[New Plan]]"),
        ("[[old plan]]", "[[New Plan]]"),
        ("[[Old Plan.md]]", "[[New Plan.md]]"),
        ("[[Old Plan|the plan]]", "[[New Plan|the plan]]"),
        ("[[Old Plan#Next steps]]", "[[New Plan#Next steps]]"),
        ("[[Old Plan#Next steps|soon]]", "[[New Plan#Next steps|soon]]"),
        ("[[Notes/Old Plan]]", "[[Notes/New Plan]]"),
        ("[plan](Notes/Old%20Plan.md)", "[plan](Notes/New%20Plan.md)"),
        ("[plan](Notes/Old%20Plan.md#next-steps)", "[plan](Notes/New%20Plan.md#next-steps)"),
        ("[plan](Notes/Old%20Plan.md \"A title\")", "[plan](Notes/New%20Plan.md \"A title\")"),
        ("[plan](<Notes/Old Plan.md>)", "[plan](<Notes/New Plan.md>)"),
        ("[plan](<Notes/Old Plan.md#next steps>)", "[plan](<Notes/New Plan.md#next steps>)"),
        ("[plan](/Notes/Old%20Plan.md)", "[plan](/Notes/New%20Plan.md)"),
        ("[plan](./Notes/Old%20Plan.md)", "[plan](./Notes/New%20Plan.md)"),
        ("[plan](Notes/Old%20Plan)", "[plan](Notes/New%20Plan)"),
    ];
    for (before, after) in cases {
        let moves = [("Notes/Old Plan.md", "Notes/New Plan.md")];
        assert_eq!(rewritten(before, &["Notes/Old Plan.md"], &moves), after);
    }
}

#[test]
fn everything_else_in_the_note_is_left_alone() {
    let text = "Old Plan, [[Other]], [site](https://example.com/Old%20Plan.md), [[Missing]] and `[[Old Plan]]`.\r\n\
                \\[[Old Plan]] is escaped.\r\n```\r\n[[Old Plan]]\r\n```\r\nCafé 👩‍👩‍👧 [[Old Plan]] end\r\n";
    let expected = text.replace("👧 [[Old Plan]]", "👧 [[New Plan]]");
    assert_eq!(rewritten(text, &["Old Plan.md", "Other.md"], &[("Old Plan.md", "New Plan.md")]), expected);
}

#[test]
fn tables_keep_their_columns() {
    let table = "| a | b |\n|---|---|\n| [[Old\\|label]] | [[Old#Top\\|x]] |";
    assert_eq!(rewritten(table, &["Old.md"], &[("Old.md", "New.md")]), table.replace("Old", "New"));
}

#[test]
fn pictures_pdfs_and_books() {
    let text = "![[chart.png|300]] ![Chart|300](img/chart.png) ![Chart](<img/chart.png>)\n\
                [p. 12](Paper.pdf#page=12) [[Paper.pdf#page=3]] [passage](Book.epub#epubcfi%28/6/4%29)";
    let expected = "![[growth 2.png|300]] ![Chart|300](img/growth%202.png) ![Chart](<img/growth 2.png>)\n\
                    [p. 12](Study.pdf#page=12) [[Study.pdf#page=3]] [passage](Novel.epub#epubcfi%28/6/4%29)";
    let files = ["img/chart.png", "Paper.pdf", "Book.epub"];
    let moves = [("img/chart.png", "img/growth 2.png"), ("Paper.pdf", "Study.pdf"), ("Book.epub", "Novel.epub")];
    assert_eq!(rewritten(text, &files, &moves), expected);
    assert_eq!(
        rewritten(
            "![[Paper.pdf]] ![[Paper.pdf#page=3&height=500]] ![x](Files/Paper.pdf#page=2)",
            &["Files/Paper.pdf"],
            &[("Files/Paper.pdf", "Files/My Study.pdf")]
        ),
        "![[My Study.pdf]] ![[My Study.pdf#page=3&height=500]] ![x](Files/My%20Study.pdf#page=2)"
    );
    assert_eq!(
        rewritten("[![a](a.png)](b.md)", &["a.png", "b.md"], &[("a.png", "c.png"), ("b.md", "d.md")]),
        "[![a](c.png)](d.md)"
    );
}

#[test]
fn a_note_and_a_folder_with_the_same_name() {
    let files = ["Projects.md", "Projects/A.md"];
    assert_eq!(rewritten("[[Projects]]", &files, &[("Projects", "Jobs")]), "[[Projects]]");
    assert_eq!(rewritten("[[Projects]]", &files, &[("Projects.md", "Jobs.md")]), "[[Jobs]]");
}

#[test]
fn notes_that_share_a_name() {
    let files = ["A/Plan.md", "B/Plan.md"];
    let moves = [("A/Plan.md", "A/Draft.md")];
    assert_eq!(
        rewritten_in("[[A/Plan]] [[B/Plan]] [[Plan]]", "B/Home.md", "B/Home.md", &files, &moves),
        "[[A/Draft]] [[B/Plan]] [[Plan]]"
    );
    assert_eq!(rewritten("[[Plan]]", &files, &moves), "[[Draft]]", "it always opened the one that is gone now");
    assert_eq!(
        rewritten("[[Draft]] [[Plan]]", &["A/Draft.md", "B/Plan.md"], &[("A/Draft.md", "A/Plan.md")]),
        "[[A/Plan]] [[B/Plan]]"
    );
    let files = ["Deep/er/Plan.md", "Longer/Plan.md"];
    assert_eq!(
        rewritten("[[Plan]]", &files, &[("Longer", "Very/much/deeper")]),
        "[[Very/much/deeper/Plan]]",
        "another one is the closest now"
    );
}

#[test]
fn names_that_do_not_fit_into_a_wikilink() {
    let moves = [("Notes.md", "C# [draft].md")];
    assert_eq!(
        rewritten("[[Notes]] [[Notes#Top|see]]", &["Notes.md"], &moves),
        "[C# (draft)](C%23%20%5Bdraft%5D.md) [see](C%23%20%5Bdraft%5D.md#Top)"
    );
    assert_eq!(rewritten("![[a.png|300]]", &["a.png"], &[("a.png", "a#.png")]), "![a#|300](a%23.png)");
}

#[test]
fn names_in_other_languages_stay_readable() {
    let moves = [("电池.md", "电芯.md")];
    assert_eq!(rewritten("[[电池]] [笔记](电池.md)", &["电池.md"], &moves), "[[电芯]] [笔记](电芯.md)");
    let moves = [("Über.md", "Höhe 1.md")];
    assert_eq!(
        rewritten("[a](<Über.md>) [b](%C3%9Cber.md)", &["Über.md"], &moves),
        "[a](<Höhe 1.md>) [b](H%C3%B6he%201.md)"
    );
}

#[test]
fn a_folder_with_another_name() {
    let files = ["Work/Plan.md", "Work/img/a.png", "Other.md"];
    assert_eq!(
        rewritten("[[Work/Plan]] [[Plan]] [p](Work/Plan.md) ![a](Work/img/a.png)", &files, &[("Work", "Job 1")]),
        "[[Job 1/Plan]] [[Plan]] [p](Job%201/Plan.md) ![a](Job%201/img/a.png)"
    );
    assert_eq!(
        rewritten_in(
            "[p](Plan.md) [o](../Other.md) [w](../Work/Plan.md) [[Work/Plan]]",
            "Work/Home.md",
            "Job/Home.md",
            &files,
            &[("Work", "Job")]
        ),
        "[p](Plan.md) [o](../Other.md) [w](Plan.md) [[Job/Plan]]",
        "also in a note inside of it"
    );
}

#[test]
fn a_moved_note_takes_its_links_along() {
    assert_eq!(
        rewritten_in(
            "[o](Other.md) ![a](img/a.png) [[Other]] [[Home]]",
            "Home.md",
            "Archive/Home.md",
            &["Other.md", "img/a.png"],
            &[("Home.md", "Archive/Home.md")]
        ),
        "[o](../Other.md) ![a](../img/a.png) [[Other]] [[Home]]"
    );
}

#[test]
fn several_renames_at_once() {
    let moves = [("A.md", "T.md"), ("B.md", "A.md"), ("T.md", "B.md")];
    assert_eq!(rewritten("[[A]] [[B]]", &["A.md", "B.md"], &moves), "[[B]] [[A]]", "two notes that swap names");
}

#[test]
fn another_case_changes_nothing() {
    assert_eq!(rewritten("[[plan]] [p](plan.md)", &["plan.md"], &[("plan.md", "Plan.md")]), "[[plan]] [p](plan.md)");
}

#[test]
fn a_tag_in_the_name() {
    let moves = [("Notes/Plan.md", "Notes/Plan #todo.md"), ("a.png", "a #done.png")];
    assert_eq!(
        rewritten(
            "[[Plan]] [[Plan.md#Top|x]] [p](Notes/Plan.md) ![a](a.png) ![[a.png]]",
            &["Notes/Plan.md", "a.png"],
            &moves
        ),
        "[[Plan]] [[Plan.md#Top|x]] [p](Notes/Plan%20%23todo.md) ![a](a%20%23done.png) ![[a.png]]"
    );
    assert_eq!(rewritten("[[Plan]]", &["Plan #todo.md"], &[("Plan #todo.md", "Draft #todo.md")]), "[[Draft]]");
}

#[test]
fn what_cannot_be_changed_is_counted() {
    let text = "[plan]\n\n[plan]: Old.md";
    let result = Case::new(text, "Home.md", &["Old.md"], &[("Old.md", "New.md")]).rewrite(text, "Home.md");
    assert_eq!(result, Some(Rewritten { text: text.into(), updated: 0, broken: 1 }));
}
