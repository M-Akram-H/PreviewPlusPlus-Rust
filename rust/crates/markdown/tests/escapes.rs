//! A backslash in front of a sign makes it a letter like any other, and is not seen itself.
//!
//! Swift: MarkdownHTMLRenderingTests.swift

use markdown::{RenderStyle, Resolver};

struct Files;

impl Resolver for Files {
    fn resolve(&self, target: &str, _: bool, _: &str) -> Option<String> {
        Some(target.to_owned())
    }
    fn file_url(&self, path: &str) -> String {
        path.to_owned()
    }
    fn pdf_page_url(&self, path: &str, _: usize) -> String {
        path.to_owned()
    }
}

/// With and without HTML in notes, which has to come to the same.
fn assert_shown(note: &str, expected: &str) {
    for with_html in [true, false] {
        let style = RenderStyle { html: with_html, ..Default::default() };
        let html = markdown::render(note, "here.md", &Files, style).html;
        assert!(html.contains(expected), "{note} should have {expected}, but is\n{html}");
    }
}

fn math(latex: &str) -> String {
    format!("<span class=\"math-inline\">{latex}</span>")
}

#[test]
fn escaped_dollars_are_money() {
    assert_shown(r"Tickets cost \$5 to 10\$", ">Tickets cost $5 to 10$<");
    assert_shown(r"**\$5** and x", "<strong>$5</strong> and x");
    assert_shown("$5 and $10", ">$5 and $10<");
    assert_shown(r"\$5 is $x$", &format!("$5 is {}", math("x")));
}

#[test]
fn every_escaped_sign_loses_its_backslash() {
    assert_shown(r"\$ \< \> \= \+ \~ \^ \| \`", ">$ &lt; &gt; = + ~ ^ | `<");
    assert_shown(
        r"\! \# \% \& \( \) \* \, \- \. \/ \: \; \? \@ \[ \\ \] \_ \{ \}",
        r">! # % &amp; ( ) * , - . / : ; ? @ [ \ ] _ { }<",
    );
    assert_shown(r"\a \1 \é", r">\a \1 \é<");
    assert_shown(r"\~\~kept\~\~ \=\=kept\=\= \`kept\`", ">~~kept~~ ==kept== `kept`<");
    assert_shown(r"\<b>", ">&lt;b&gt;<");
}

#[test]
fn formulas_read_a_backslash_and_the_next_sign_together() {
    assert_shown(r"$\$5$", &math(r"\$5"));
    assert_shown(r"$5\$$", &math(r"5\$"));
    assert_shown(r"$\{a \| b\}$ and $c$", &format!("{} and {}", math(r"\{a \| b\}"), math("c")));
    assert_shown(r"\\$x$", &format!(r"\{}", math("x")));
    assert_shown(r"$x\\$", &math(r"x\\"));
    assert_shown(r"$x\$", ">$x$<");
}

#[test]
fn code_stays_as_typed() {
    assert_shown(r"`\$5 \< \|` and `C:\`", r"<code>\$5 \&lt; \|</code> and <code>C:\</code>");
    assert_shown("```\n\\$a to b\\$\n```", r"\$a to b\$");
}

#[test]
fn cells_and_pictures_too() {
    assert_shown("| Name | Price |\n|---|---|\n| a \\| b | \\$5 to 10\\$ |", "<td>a | b</td><td>$5 to 10$</td>");
    assert_shown("| Note |\n|---|\n| [[Fair\\|Summer fair]] |", ">Summer fair</a>");
    assert_shown(r"![Costs \$5 \<net\>](price.png)", "alt=\"Costs $5 &lt;net&gt;\"");
}
