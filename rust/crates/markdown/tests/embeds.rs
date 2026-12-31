//! What a note shows of other files (Swift: MarkdownFileEmbedTests.swift).

use markdown::{RenderStyle, Resolver};
use model::markdown::RenderedNote;

/// A workspace with a few notes. Paths without a folder are found wherever they are.
struct Files;

const NOTES: &[(&str, &str)] = &[
    (
        "a/Other.md",
        "---\ntags: [x]\n---\nIntro $x$ ^intro\n\n## Part\n- [ ] task\n\n[near](Near.md) ![](pic.png)\n# Next",
    ),
    ("a/Near.md", "Near"),
    ("Loop.md", "Before\n![[Loop]]\nAfter"),
    ("Open.md", "<div><b>never closed"),
];

impl Resolver for Files {
    fn resolve(&self, target: &str, wiki: bool, from: &str) -> Option<String> {
        let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
        let beside = if folder.is_empty() { target.to_owned() } else { format!("{folder}/{target}") };
        let known = NOTES.iter().map(|(path, _)| *path).chain(["a/pic.png", "song.mp3", "clip.mp4", "Letter.docx"]);
        let is_it = |path: &&str| *path == beside || wiki && path.rsplit('/').next() == Some(&format!("{target}.md"));
        known.into_iter().find(is_it).map(str::to_owned)
    }
    fn note(&self, path: &str) -> Option<String> {
        NOTES.iter().find(|(known, _)| *known == path).map(|(_, text)| (*text).to_owned())
    }
    fn file_url(&self, path: &str) -> String {
        format!("/file?path={path}")
    }
    fn pdf_page_url(&self, path: &str, page: usize) -> String {
        format!("/pdf?path={path}&page={page}")
    }
}

fn note(text: &str) -> RenderedNote {
    markdown::render(text, "Here.md", &Files, RenderStyle { marks_blocks: true, ..Default::default() })
}

#[test]
fn a_note_shows_another_one() {
    let shown = note("one\n![[Other]]\ntwo");
    let html = &shown.html;
    assert!(html.starts_with("<p data-block=\"\">one</p>\n<div class=\"note-embed\" data-block=\"\">"), "{html}");
    assert!(html.contains("data-path=\"a/Other.md\"") && html.contains(">Other</a>"), "{html}");
    assert!(html.contains("Intro") && !html.contains("^intro") && !html.contains("tags"), "{html}");
    // Its own links and pictures start in its own folder.
    assert!(html.contains("data-path=\"a/Near.md\"") && html.contains("/file?path=a/pic.png"), "{html}");
    // Its boxes are not those of this note, and neither are its headings.
    assert!(html.contains("disabled") && !html.contains("data-line") && !html.contains("id=\"part\""), "{html}");
    assert!(html.trim_end().ends_with("</div><p data-block=\"\">two</p>"), "{html}");
    assert!(shown.has_math && shown.headings.is_empty());
    assert_eq!(shown.blocks, [(0, 3), (1, 2), (2, 2)]);
    assert_eq!(shown.links.iter().map(|link| link.label.as_str()).collect::<Vec<_>>(), ["Other"]);
}

#[test]
fn a_part_of_a_note_can_be_shown() {
    let part = note("![[Other#Part]]").html;
    assert!(part.contains("Other › Part</a>") && part.contains("data-anchor=\"part\""), "{part}");
    assert!(part.contains("task") && !part.contains("Intro") && !part.contains("Next"), "{part}");
    assert!(part.starts_with("<div"), "nothing is left of the paragraph: {part}");
    let block = note("![[Other#^intro]]").html;
    assert!(block.contains(">Other</a>") && block.contains("Intro") && !block.contains("Part"), "{block}");
}

#[test]
fn what_cannot_be_shown_is_a_link() {
    let missing = note("![[Gone]]").html;
    assert!(missing.contains("class=\"missing\"") && missing.contains("data-target=\"Gone\""), "{missing}");
    for text in ["![[Other#No such part]]", "see ![[Other]]", "- ![[Other]]", "![[Letter.docx]]"] {
        let html = note(text).html;
        assert!(html.contains("class=\"document\"") && !html.contains("note-embed"), "{html}");
    }
    let named = note("see ![[Other#^intro]] and [[Other#^intro]] and ![[Other|this]]").html;
    assert_eq!((named.matches(">Other</a>").count(), named.matches(">this</a>").count()), (2, 1), "{named}");
}

#[test]
fn notes_that_show_each_other_come_to_an_end() {
    let html = note("![[Loop]]").html;
    assert_eq!(html.matches("note-embed\"").count(), 1, "{html}");
    assert!(html.contains("Before") && html.contains("After"));
}

#[test]
fn html_that_is_never_closed_stays_in_its_note() {
    let html = note("![[Open]]\n\nafter").html;
    assert!(html.contains("never closed</b></div></div>"), "{html}");
}

#[test]
fn sound_and_video_play() {
    let html = note("![[song.mp3]]\n![](clip.mp4)").html;
    assert!(html.contains("<audio src=\"/file?path=song.mp3\""), "{html}");
    assert!(html.contains("<video src=\"/file?path=clip.mp4\"") && html.contains("controls"), "{html}");
    assert!(note("![[gone.mp3]]").html.contains("class=\"missing\""));
    let own = note("<video src=\"https://example.org/x.mp4\" autoplay></video>").html;
    assert!(own.contains("<video></video>"), "{own}");
}

#[test]
fn comments_and_names_are_not_for_readers() {
    let shown = note("a %%secret\nmore%% b ^name\n\n- [] task\n\nc^[a *note*]");
    let html = &shown.html;
    assert!(!html.contains("secret") && !html.contains("^name") && !html.contains("%%"), "{html}");
    assert!(html.contains("<input type=\"checkbox\" data-line=\"3\">"), "{html}");
    assert!(html.contains("footnote-reference") && html.contains("a <em>note</em>"), "{html}");
    // Clicking the footnote's words leads to the line it is written in.
    assert_eq!(shown.blocks.last(), Some(&(5, 5)));
}
