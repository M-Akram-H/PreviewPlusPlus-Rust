//! Notes, books, links and tags.

use super::{
    Project, Result, encode,
    request::{finding, get, post, put, send},
};
use gloo_net::http::Method;
use model::{
    ask::Excerpt,
    book::{Book, BookMark, BookMatch, BookMemory, BookState},
    file::{SaveText, SavedText, TextFile},
    highlights::HighlightPart,
    link::{Graph, GraphPlaces, LinkedNote, Mention, NoteNames, UnlinkedMention},
    markdown::{RenderRequest, RenderedNote},
    search::{FindOptions, FindRequest},
};
use std::ops::Range;
use uuid::Uuid;

impl Project {
    pub async fn text(self, path: &str) -> Result<TextFile> {
        get(&self.about("text", path)).await
    }

    pub async fn save_text(self, path: &str, save: &SaveText) -> Result<SavedText> {
        put(&self.about("text", path), save).await
    }

    /// Words that are in no file yet, if `window` or a window that is gone has left some.
    pub async fn kept_words(self, path: &str, window: Uuid) -> Result<Option<String>> {
        get(&format!("{}&window={window}", self.about("kept", path))).await
    }

    pub async fn keep_words(self, path: &str, window: Uuid, words: &str) -> Result<()> {
        put(&format!("{}&window={window}", self.about("kept", path)), &words).await
    }

    pub async fn let_words_go(self, path: &str) -> Result<()> {
        send(Method::DELETE, &self.about("kept", path), &()).await
    }

    /// The HTML of every slide of a note.
    pub async fn slides(self, note: &RenderRequest) -> Result<Vec<String>> {
        post(&self.at("slides"), note).await
    }

    pub async fn render(self, note: &RenderRequest) -> Result<RenderedNote> {
        post(&self.at("render"), note).await
    }

    pub async fn find(self, request: &FindRequest) -> Result<Vec<Range<usize>>> {
        post(&self.at("find"), request).await
    }

    pub async fn backlinks(self, path: &str) -> Result<Vec<Mention>> {
        get(&self.about("backlinks", path)).await
    }

    pub async fn unlinked(self, path: &str) -> Result<Vec<UnlinkedMention>> {
        get(&self.about("unlinked", path)).await
    }

    pub async fn tagged(self, tag: &str) -> Result<Vec<Mention>> {
        get(&self.at(&format!("tagged?tag={}", encode(tag)))).await
    }

    pub async fn names(self) -> Result<NoteNames> {
        get(&self.at("names")).await
    }

    /// The note that a wikilink calls `name`, in the note at `from`. `None` if there is no such note.
    pub async fn linked(self, name: &str, from: &str) -> Result<Option<LinkedNote>> {
        get(&self.at(&format!("linked?target={}&wiki=true&from={}", encode(name), encode(from)))).await
    }

    /// The text around a page or chapter, with room for `limit` characters.
    pub async fn excerpt(self, path: &str, place: usize, limit: usize) -> Result<Excerpt> {
        get(&format!("{}&place={place}&limit={limit}", self.about("excerpt", path))).await
    }

    /// The highlights and notes of all PDFs and books, from the file with this number on.
    pub async fn highlights(self, from: usize) -> Result<HighlightPart> {
        get(&self.at(&format!("highlights?from={from}"))).await
    }

    pub async fn graph(self) -> Result<Graph> {
        get(&self.at("graph")).await
    }

    pub async fn graph_places(self) -> Result<GraphPlaces> {
        get(&self.at("graph/places")).await
    }

    pub async fn save_graph_places(self, places: &GraphPlaces) -> Result<()> {
        put(&self.at("graph/places"), places).await
    }

    pub async fn book(self, path: &str) -> Result<Book> {
        get(&self.about("book/info", path)).await
    }

    pub async fn book_search(self, path: &str, query: &str, options: FindOptions) -> Result<Vec<BookMatch>> {
        get(&format!("{}&{}", self.about("book/search", path), finding(query, options))).await
    }

    /// How a book was left, and what was marked in it.
    pub async fn book_memory(self, path: &str) -> Result<BookMemory> {
        get(&self.about("book/memory", path)).await
    }

    pub async fn save_book_state(self, path: &str, state: &BookState) -> Result<()> {
        put(&self.about("book/memory", path), state).await
    }

    pub async fn save_book_mark(self, path: &str, mark: &BookMark) -> Result<()> {
        put(&self.about("book/marks", path), mark).await
    }

    pub async fn delete_book_mark(self, id: Uuid) -> Result<()> {
        send(Method::DELETE, &format!("{}?id={id}", self.at("book/marks")), &()).await
    }

    /// The address of a file inside a book. `href` keeps its slashes, so relative links work.
    pub fn book_file_url(self, path: &str, href: &str) -> String {
        let href = href.split('/').map(encode).collect::<Vec<_>>().join("/");
        self.at(&format!("book/files/{}/{href}", encode(path)))
    }
}
