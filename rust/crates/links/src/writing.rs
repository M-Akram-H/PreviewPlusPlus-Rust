//! Writes a link to a file into a note.
//!
//! Swift: formatAttachmentLink in FileSystemService.swift, attachmentLinks in WorkspaceSessionController+Markdown.swift

use crate::{
    Index,
    names::untagged_name,
    rewriting::spelling::{PLAIN, encoded, relative},
};
use model::{
    document::DocumentKind,
    embed::Embed,
    file::{file_name, file_stem},
    settings::LinkFormat,
};

impl Index {
    /// A link to `file` for the note at `note`. A name alone is used only where it leads to this file, and not to
    /// another one that is called the same.
    pub fn link_to(&self, file: &str, note: &str, format: LinkFormat) -> String {
        let path = match file.rsplit_once('/') {
            Some((folder, name)) => format!("{folder}/{}", untagged_name(name)),
            None => untagged_name(file),
        };
        let without_ending =
            |path: &str| path[..path.len() - (file_name(path).len() - file_stem(path).len())].to_owned();
        let path = if is_note(file) { without_ending(&path) } else { path };
        let targets = [file_name(&path).to_owned(), path];
        let leads = |target: &&String| self.names.find(target, true, note) == Some(file);
        let target = targets.iter().find(leads).filter(|_| format == LinkFormat::Wikilink);
        link_to(file, note, target.map(String::as_str))
    }
}

/// `![[name]]` or `![name](path)`, without the `!` for a file that no note can show. `wiki` is what a wikilink says to
/// find the file, if it should be one.
pub fn link_to(file: &str, note: &str, wiki: Option<&str>) -> String {
    let sign = if Embed::is_shown(file) { "!" } else { "" };
    let name = untagged_name(file_name(file));
    let shown = if is_note(file) { file_stem(&name) } else { &name };
    // Such signs end a link early, as the `#` of a tag in the name of a file does.
    let is_safe = |target: &str, signs: &str| !target.contains(|char| signs.contains(char));
    if let Some(target) = wiki.filter(|target| is_safe(target, "[]#%|^")) {
        return if sign.is_empty() && target != shown {
            format!("[[{target}|{shown}]]")
        } else {
            format!("{sign}[[{target}]]")
        };
    }
    let path = relative(note, file);
    if wiki.is_some() || !is_safe(&path, "[]#%|^()<>") {
        // A bracket in the label would end it.
        let label =
            if sign.is_empty() { shown.replace(['[', ']'], "") } else { file_stem(shown).replace(['[', ']'], "") };
        return format!("{sign}[{label}]({})", encoded(&path, PLAIN, true));
    }
    let path = if path.contains(' ') { format!("<{path}>") } else { path };
    format!("{sign}[{}]({path})", file_stem(shown))
}

fn is_note(file: &str) -> bool {
    DocumentKind::detect(file) == Some(DocumentKind::Markdown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use library::Folder;

    /// Swift: testLinksForDroppedFiles in NoteLinkingTests.swift
    #[test]
    fn every_file_gets_the_link_that_fits() {
        let link = |file, wiki| link_to(file, "a/Note.md", wiki);
        assert_eq!(link("x.docx", Some("x.docx")), "[[x.docx]]");
        assert_eq!(link("x.docx", None), "[x](../x.docx)");
        assert_eq!(link("B.md", Some("B")), "[[B]]");
        assert_eq!(link("x.mp4", Some("x.mp4")), "![[x.mp4]]");
        assert_eq!(link("f/x.zip", Some("f/x.zip")), "[[f/x.zip|x.zip]]");
        assert_eq!(link("C #1.zip", Some("C #1.zip")), "[C #1.zip](../C%20%231.zip)");
        assert_eq!(link("a/n.assets/x.png", None), "![x](n.assets/x.png)");
        assert_eq!(link("attachments/x y.png", None), "![x y](<../attachments/x y.png>)");
        assert_eq!(link("Ü (1).png", None), "![Ü (1)](../Ü%20%281%29.png)");
        assert_eq!(link_to("/a/n.assets/x.png", "/a/n.md", None), "![x](n.assets/x.png)");
    }

    #[test]
    fn a_name_that_leads_elsewhere_gets_its_folder() {
        let temp = tempfile::tempdir().unwrap();
        for path in ["a/Note.md", "a/x.zip", "b/x.zip", "b/Plan #todo.md", "b/only.png"] {
            let path = temp.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let mut index = Index::default();
        index.refresh(&Folder::open(temp.path()).unwrap()).unwrap();
        let link = |file| index.link_to(file, "a/Note.md", LinkFormat::Wikilink);
        assert_eq!(link("a/x.zip"), "[[x.zip]]");
        assert_eq!(link("b/x.zip"), "[[b/x.zip|x.zip]]");
        assert_eq!(link("b/Plan #todo.md"), "[[Plan]]");
        assert_eq!(link("b/only.png"), "![[only.png]]");
        assert_eq!(link("b/unknown.png"), "![unknown](../b/unknown.png)");
        assert_eq!(index.link_to("b/only.png", "a/Note.md", LinkFormat::Markdown), "![only](../b/only.png)");
    }
}
