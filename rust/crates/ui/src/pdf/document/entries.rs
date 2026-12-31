//! What is being entered into the form of a PDF.
//!
//! Like other changes, it shows at once and is saved in the background. Words are saved when the typing pauses, so
//! that neither a crash nor a closed tab loses them (Swift: pdfFormDidChange).

use super::PdfDocument;
use leptos::prelude::*;
use model::pdf::{FieldValue, FormField, PdfEdit};

/// Something that the picture of the page does not show yet.
#[derive(Clone, PartialEq)]
pub struct Entry {
    field: String,
    value: FieldValue,
    /// The number of the job that saves it. Without one, somebody is still typing.
    job: Option<u64>,
    is_saved: bool,
}

/// Remembers the latest value of a field.
fn put(entries: &mut Vec<Entry>, field: &str, value: FieldValue, job: Option<u64>) {
    entries.retain(|entry| entry.field != field);
    entries.push(Entry { field: field.to_owned(), value, job, is_saved: false });
}

/// The file has everything up to the job `number`.
fn saved(entries: &mut Vec<Entry>, number: u64, is_step: bool) {
    let is_done = |entry: &Entry| entry.job.is_some_and(|job| job <= number);
    entries.iter_mut().filter(|entry| is_done(entry)).for_each(|entry| entry.is_saved = true);
    // After "Undo", the file knows better.
    entries.retain(|entry| !(is_step && entry.is_saved));
}

impl PdfDocument {
    /// The fields of a page, as the file has them.
    pub fn fields(self, page: usize) -> Vec<FormField> {
        let all = self.info.with(|info| {
            let info = info.as_ref().filter(|info| info.rights.can_fill)?;
            Some(info.fields.iter().filter(|field| field.page == page).cloned().collect())
        });
        all.unwrap_or_default()
    }

    /// The field with what was entered, and whether the picture of the page still lacks that.
    pub fn entered(self, field: &FormField) -> (FormField, bool) {
        self.entries.with(|entries| match entries.iter().find(|entry| entry.field == field.id) {
            Some(entry) if !entry.is_saved => (field.with(&entry.value), true),
            Some(_) => (field.clone(), true),
            None => (field.clone(), false),
        })
    }

    pub fn is_typing(self) -> bool {
        self.entries.with(|entries| entries.iter().any(|entry| entry.job.is_none()))
    }

    pub(super) fn has_new_entries(self) -> bool {
        self.entries.with_untracked(|entries| entries.iter().any(|entry| !entry.is_saved))
    }

    /// Somebody has written something, and may go on.
    pub fn type_in(self, field: &str, value: FieldValue) {
        self.entries.update(|entries| put(entries, field, value, None));
        self.typing.run(move || self.finish_typing());
    }

    /// Saves the words that are being written.
    pub fn finish_typing(self) {
        let typed = self.entries.try_with_untracked(|entries| {
            entries.iter().filter(|entry| entry.job.is_none()).cloned().collect::<Vec<_>>()
        });
        for Entry { field, value, .. } in typed.unwrap_or_default() {
            self.fill(&field, value);
        }
    }

    pub fn fill(self, field: &str, value: FieldValue) {
        self.edit(PdfEdit::FillField { id: field.to_owned(), value });
    }

    pub(super) fn entry_sent(self, edit: &PdfEdit, job: u64) {
        if let PdfEdit::FillField { id, value } = edit
            && *value != FieldValue::Pressed
        {
            self.entries.update(|entries| put(entries, id, value.clone(), Some(job)));
        }
    }

    pub(super) fn entries_saved(self, number: u64, is_step: bool) {
        self.entries.try_update(|entries| saved(entries, number, is_step));
    }

    /// The picture of a page has arrived, with everything saved so far in it.
    pub(super) fn entries_drawn(self, page: usize) {
        let here: Vec<_> = untrack(|| self.fields(page)).into_iter().map(|field| field.id).collect();
        let is_done = |entry: &Entry| entry.is_saved && here.contains(&entry.field);
        if self.entries.with_untracked(|entries| entries.iter().any(is_done)) {
            self.entries.update(|entries| entries.retain(|entry| !is_done(entry)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> FieldValue {
        FieldValue::Text(text.into())
    }

    #[test]
    fn typing_goes_on_while_the_first_words_are_saved() {
        let mut entries = Vec::new();
        put(&mut entries, "name", text("A"), Some(1));
        put(&mut entries, "name", text("Ad"), None);
        saved(&mut entries, 1, false);
        assert!(entries.len() == 1 && entries[0].value == text("Ad") && !entries[0].is_saved);
        put(&mut entries, "name", text("Ada"), Some(2));
        saved(&mut entries, 2, false);
        assert!(entries[0].is_saved);
        saved(&mut entries, 3, true);
        assert!(entries.is_empty(), "after a step back the file knows better");
    }
}
