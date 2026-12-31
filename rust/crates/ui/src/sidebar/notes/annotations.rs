use super::{COPY, SpaceEmpty, SpaceHeader, card::Card};
use crate::{
    browser,
    pdf::Viewer,
    steering::use_rows,
    widgets::{Glyph, Icon, IconButton, Menu, MenuItem, MenuLine, PopupAt},
};
use leptos::{ev, prelude::*};
use model::{
    citation::Source,
    pdf::{Annotation, AnnotationShape, OutlineItem, PageLink, PageLinkTarget, Rect},
    search::Place,
    settings::Listed,
};

/// Something on a page that has a card in the list.
#[derive(Clone, PartialEq)]
#[expect(clippy::large_enum_variant, reason = "almost all of them are annotations")]
pub enum Entry {
    Annotation(Annotation),
    /// From the file itself, such as the entries of a table of contents.
    Link(PageLink),
}

impl Entry {
    pub const fn place(&self) -> (usize, Rect) {
        match self {
            Self::Annotation(annotation) => (annotation.page, annotation.bounds),
            Self::Link(link) => (link.page, link.bounds),
        }
    }

    const fn is_listed(&self, listed: Listed) -> bool {
        match self {
            Self::Annotation(annotation) => listed.shows(&annotation.shape),
            Self::Link(PageLink { target: PageLinkTarget::Url(_), .. }) => listed.hyperlinks,
            Self::Link(_) => listed.links,
        }
    }

    /// The words of an entry that has some of its own.
    pub fn words(&self) -> Option<&str> {
        match self {
            Self::Annotation(annotation) => match &annotation.shape {
                shape @ (AnnotationShape::Markup { .. }
                | AnnotationShape::Note { .. }
                | AnnotationShape::TextBox { .. }) => Some(shape.excerpt()),
                _ => None,
            },
            Self::Link(_) => None,
        }
    }
}

#[component]
fn BookmarkCard(viewer: Viewer, bookmark: OutlineItem) -> impl IntoView {
    let menu = PopupAt::new(None);
    let page = bookmark.page;
    let context_menu = move |event: ev::MouseEvent| {
        event.prevent_default();
        menu.set(Some(browser::pointer(&event)));
    };
    view! {
        <button type="button" class="card" on:click=move |_| viewer.go_to(page) on:contextmenu=context_menu>
            <span class="card-head">
                <span class="card-dot" style:background="var(--label)"></span>
                <Icon glyph=Glyph::BookmarkFilled />
                "Bookmark"
                <span class="count">{format!("p.{}", page + 1)}</span>
            </span>
            <span class="card-text">{bookmark.title}</span>
        </button>
        <Menu at=menu>
            <MenuItem label=format!("Jump to Page {}", page + 1) press=move |()| viewer.go_to(page) />
            <MenuLine />
            <MenuItem label="Remove Bookmark" danger=true press=move |()| viewer.toggle_bookmark(page) />
        </Menu>
    }
}

/// The bookmarks, and everything that was marked in reading order.
#[component]
pub fn Annotations(viewer: Viewer) -> impl IntoView {
    let entries = Memo::new(move |_| {
        let listed = viewer.app.settings.with(|settings| settings.views.listed);
        let annotations = viewer.document.annotations.get().into_iter().map(Entry::Annotation);
        let links = viewer.document.links.get().into_iter().map(Entry::Link);
        let mut entries = annotations.chain(links).filter(|entry| entry.is_listed(listed)).collect::<Vec<_>>();
        entries.sort_by(|a, b| {
            let ((page, at), (other_page, other)) = (a.place(), b.place());
            page.cmp(&other_page).then(at.y.total_cmp(&other.y))
        });
        entries
    });
    let bookmarks = Memo::new(move |_| {
        let is_listed = viewer.app.settings.with(|settings| settings.views.listed.bookmarks);
        let info = viewer.document.info;
        if is_listed {
            info.with(|info| info.iter().flat_map(|info| info.bookmarks.clone()).collect())
        } else {
            Vec::new()
        }
    });
    let count = move || entries.with(Vec::len) + bookmarks.with(Vec::len);
    let has_words = Memo::new(move |_| entries.with(|entries| entries.iter().any(|entry| entry.words().is_some())));
    let copy_all = move |_| {
        let file = viewer.app.cited(&viewer.document.path.get_untracked());
        let quote = |entry: &Entry| Some(Source::new(&file, Some(Place::Page(entry.place().0))).quote(entry.words()?));
        let quotes = entries.with_untracked(|all| all.iter().filter_map(quote).collect::<Vec<_>>().join("\n\n"));
        viewer.app.copy_quotes(&file, &quotes);
    };
    let list = NodeRef::new();
    use_rows(viewer.app, list);
    view! {
        <SpaceHeader title="Highlights & Notes" count=Signal::derive(move || Some(count()))>
            <Show when=move || has_words.get()>
                <IconButton
                    glyph=Glyph::Copy
                    label=COPY
                    in_bar=true
                    detail=Signal::stored(Some("Copies the ones shown, with their sources".to_owned()))
                    press=copy_all
                />
            </Show>
        </SpaceHeader>
        <div class="space-line"></div>
        <Show
            when=move || { count() > 0 }
            fallback=|| view! {
                <SpaceEmpty
                    glyph=Glyph::Brain
                    title="No Highlights or Notes"
                    text="Bookmarks, highlights, underlines, sticky notes, text boxes, and ink strokes in this PDF will appear here."
                />
            }
        >
            <div class="space-scroll cards" node_ref=list>
                {move || bookmarks.get().into_iter().map(|bookmark| view! { <BookmarkCard viewer bookmark /> }).collect_view()}
                {move || entries.get().into_iter().map(|entry| view! { <Card entry viewer /> }).collect_view()}
            </div>
        </Show>
    }
}
