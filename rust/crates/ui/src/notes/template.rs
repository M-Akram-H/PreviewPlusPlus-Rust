//! Notes that others are made from, and where the note of a day goes.
//!
//! Swift: MarkdownTemplate.swift, openDailyNote in WorkspaceSessionController+NewNotes.swift

use super::moment::Moment;
use model::{
    file::{file_stem, join},
    settings::{DAILY_FORMAT, NoteSettings},
};

/// Fills in `{{title}}`, `{{date}}`, `{{time}}` and `{{date:D. MMMM}}`, the way Obsidian does.
pub fn fill(template: &str, title: &str, now: &Moment) -> String {
    let (mut filled, mut rest) = (String::new(), template);
    while let Some((before, after)) = rest.split_once("{{") {
        filled.push_str(before);
        let value = after.split_once("}}").and_then(|(field, after)| Some((value(field, title, now)?, after)));
        if let Some((value, after)) = value {
            filled.push_str(&value);
            rest = after;
        } else {
            filled.push_str("{{");
            rest = after;
        }
    }
    filled + rest
}

/// What a field stands for. `None` if it is none.
fn value(field: &str, title: &str, now: &Moment) -> Option<String> {
    let (name, format) = field.split_once(':').map_or((field, None), |(name, format)| (name, Some(format)));
    if format.is_some_and(|format| format.is_empty() || format.contains(['{', '}', '\n'])) {
        return None;
    }
    match name.trim().to_lowercase().as_str() {
        "title" => Some(title.to_owned()),
        "date" => Some(now.format(format.unwrap_or(DAILY_FORMAT))),
        "time" => Some(now.format(format.unwrap_or("HH:mm"))),
        _ => None,
    }
}

/// The path of today's note within the workspace. `None` if the settings lead out of it.
pub fn daily_note(settings: &NoteSettings, now: &Moment) -> Option<String> {
    let format = settings.daily_format.trim();
    let name = now.format(if format.is_empty() { DAILY_FORMAT } else { format });
    // The ending is always written, as `2026.12.30` would seem to have one already.
    inside(&settings.daily_folder, &format!("{name}.md"))
}

/// The template that a new daily note is made from, if there is one.
pub fn daily_template(settings: &NoteSettings) -> Option<String> {
    let wanted = Some(settings.daily_template.trim()).filter(|wanted| !wanted.is_empty())?;
    let ending = if wanted.to_lowercase().ends_with(".md") { "" } else { ".md" };
    inside(&settings.templates_folder, &format!("{wanted}{ending}"))
}

/// Joins what was typed into two fields, if that stays within the workspace.
fn inside(folder: &str, name: &str) -> Option<String> {
    let path = join(&tidy(folder), name).replace('\\', "/");
    let parts: Vec<&str> = path.split('/').map(str::trim).filter(|part| !part.is_empty() && *part != ".").collect();
    (!parts.contains(&"..")).then(|| parts.join("/"))
}

/// A folder as people type it: with a slash at one end, both or none.
fn tidy(folder: &str) -> String {
    folder.replace('\\', "/").trim_matches(['/', ' ']).to_owned()
}

/// The notes in the folder for templates, out of all `notes`.
pub fn templates(notes: Vec<String>, folder: &str) -> Vec<String> {
    let folder = tidy(folder).to_lowercase();
    let is_in = |path: &String| path.to_lowercase().strip_prefix(&folder).is_some_and(|rest| rest.starts_with('/'));
    if folder.is_empty() { Vec::new() } else { notes.into_iter().filter(is_in).collect() }
}

/// The title that a note at `path` gets.
pub fn title_of(path: &str) -> String {
    file_stem(path).to_owned()
}

#[cfg(test)]
mod tests {
    use super::{super::moment::sample, *};

    #[test]
    fn fields_are_filled_in() {
        let fill = |template: &str| fill(template, "Ada", &sample(2026, 3, 9));
        assert_eq!(fill("# {{title}}\n{{ Date }} {{time}}"), "# Ada\n2026-03-09 15:04");
        assert_eq!(fill("{{date:D. MMMM}} {{time:H}}h"), "9. März 15h");
        assert_eq!(fill("{{other}} {{title {{title}}"), "{{other}} {{title Ada");
        assert_eq!(fill("{{date:}} {{"), "{{date:}} {{");
    }

    #[test]
    fn a_day_has_its_place() {
        let path = |folder: &str, format: &str| {
            let settings =
                NoteSettings { daily_folder: folder.into(), daily_format: format.into(), ..Default::default() };
            daily_note(&settings, &sample(2026, 3, 9))
        };
        assert_eq!(path("", "").as_deref(), Some("2026-03-09.md"));
        assert_eq!(path("/Journal/", "YYYY/MM.DD").as_deref(), Some("Journal/2026/03.09.md"));
        assert_eq!(path("../Elsewhere", ""), None);
        assert_eq!(path("a\\..\\..", ""), None);
    }

    #[test]
    fn templates_are_found_whatever_the_folder_is_spelled_like() {
        let notes = || ["Templates/Day.md", "Templates 2/x.md", "a.md"].map(str::to_owned).to_vec();
        assert_eq!(templates(notes(), "/templates/"), ["Templates/Day.md"]);
        assert!(templates(notes(), " ").is_empty());
        let settings = NoteSettings { daily_template: "Day".into(), ..Default::default() };
        assert_eq!(daily_template(&settings).as_deref(), Some("Templates/Day.md"));
        assert_eq!(daily_template(&NoteSettings::default()), None);
    }
}
