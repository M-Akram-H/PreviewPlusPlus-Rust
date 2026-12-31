//! Notes and other text files.

use super::{At, Shared, in_project};
use crate::{
    error::{AppError, Result},
    projects::Project,
};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use find::Pattern;
use library::LibraryError;
use links::Index;
use markdown::{RenderStyle, Resolver};
use model::{
    app::ErrorCode,
    file::{SaveText, SavedText, TextFile},
    markdown::{RenderRequest, RenderedNote},
    search::{FindOptions, FindRequest},
};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use std::ops::Range;
use uuid::Uuid;

/// More matches than anyone goes through.
const MAX_MATCHES: usize = 5_000;
/// Notes with more bytes than this are not shown in other notes.
const MAX_SHOWN_NOTE: u64 = 2_000_000;

pub async fn read(State(app): Shared, Path(id): Path<Uuid>, Query(at): Query<At>) -> Result<Json<TextFile>> {
    in_project(app, id, move |_, project| Ok(Json(library::read_text(&project.folder, &at.path)?))).await
}

pub async fn save(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Query(at): Query<At>,
    Json(save): Json<SaveText>,
) -> Result<Json<SavedText>> {
    in_project(app, id, move |app, project| {
        let folder = &project.folder;
        let as_sent = |version| SavedText { version, text: None };
        let saved = match &save.base {
            Some(base) => match library::replace_text(folder, &at.path, base, &save.text) {
                // The app itself may have changed the file, because a document that it links to has another name now.
                Err(LibraryError::Conflict) => {
                    app.save_relinked(folder, &at.path, base, &save.text)?.ok_or(LibraryError::Conflict)?
                }
                version => as_sent(version?),
            },
            None => as_sent(library::overwrite_text(folder, &at.path, &save.text)?),
        };
        project.touch();
        Ok(Json(saved))
    })
    .await
}

/// Finds words in the text of the editor, which may be ahead of the file.
pub async fn find(Json(request): Json<FindRequest>) -> Result<Json<Vec<Range<usize>>>> {
    let pattern = pattern(&request.query, request.options)?;
    let find = move || pattern.map_or(Vec::new(), |pattern| pattern.ranges(&request.text, MAX_MATCHES));
    Ok(Json(tokio::task::spawn_blocking(find).await?))
}

/// A mistake in a regular expression is the user's to correct.
pub(super) fn pattern(query: &str, options: FindOptions) -> Result<Option<Pattern>> {
    Pattern::new(query, options).map_err(|problem| AppError::new(ErrorCode::Invalid, problem))
}

pub async fn render(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Json(note): Json<RenderRequest>,
) -> Result<Json<RenderedNote>> {
    in_project(app, id, move |app, project| {
        let style = RenderStyle { is_block: note.is_block, ..style(app)? };
        project.with_index(|index| {
            let resolver = NoteResolver { project, index, note: &note };
            Json(markdown::render(&note.text, &note.path, &resolver, style))
        })
    })
    .await
}

/// The HTML of every slide of a note.
pub async fn slides(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Json(note): Json<RenderRequest>,
) -> Result<Json<Vec<String>>> {
    in_project(app, id, move |app, project| {
        let style = style(app)?;
        project.with_index(|index| {
            let resolver = NoteResolver { project, index, note: &note };
            let html = |slide: &String| markdown::render(slide, &note.path, &resolver, style).html;
            Json(markdown::slides(&note.text).iter().map(html).collect())
        })
    })
    .await
}

/// As the user wants notes to look.
fn style(app: &crate::App) -> Result<RenderStyle> {
    let settings = app.store.settings()?.notes;
    Ok(RenderStyle {
        remote_images: settings.remote_images,
        strict_breaks: settings.strict_breaks,
        html: settings.render_html,
        is_alone: false,
        marks_blocks: true,
        is_block: false,
    })
}

struct NoteResolver<'a> {
    project: &'a Project,
    index: &'a Index,
    note: &'a RenderRequest,
}

impl Resolver for NoteResolver<'_> {
    fn resolve(&self, target: &str, wiki: bool, from: &str) -> Option<String> {
        self.project.find(self.index, target, wiki, from)
    }

    fn problem(&self, target: &str, wiki: bool, from: &str) -> Option<String> {
        self.project.problem(target, wiki, from)
    }

    fn note(&self, path: &str) -> Option<String> {
        if path == self.note.path && !self.note.is_block {
            // The editor may be ahead of the file.
            return Some(self.note.text.clone());
        }
        let real = self.project.folder.existing(path).ok()?;
        let is_small = std::fs::metadata(real).is_ok_and(|file| file.len() <= MAX_SHOWN_NOTE);
        if is_small { library::read_text(&self.project.folder, path).ok().map(|file| file.text) } else { None }
    }

    fn file_url(&self, path: &str) -> String {
        format!("/api/workspaces/{}/raw?path={}", self.project.id, encode(path))
    }

    fn pdf_page_url(&self, path: &str, page: usize) -> String {
        format!("/api/workspaces/{}/pdf/page?path={}&page={page}&scale=1.5", self.project.id, encode(path))
    }
}

fn encode(path: &str) -> String {
    utf8_percent_encode(path, NON_ALPHANUMERIC).to_string()
}
