//! Asks for the names first, then for the text of one kind of file after the other, and at last
//! for the scans, whose text has to be recognised.

use super::Panel;
use crate::browser::Debounce;
use leptos::{prelude::*, task::spawn_local};
use model::{
    app::ErrorCode,
    document::DocumentKind,
    search::{FindOptions, MOST_HITS, Scan, SearchRequest, SearchStage},
};
use std::{collections::VecDeque, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Searching,
    Done,
    /// The regular expression is wrong.
    Invalid,
}

/// What is looked for.
type Wanted = (String, FindOptions, Option<DocumentKind>);

/// Starts again whenever something else is wanted.
pub fn look(panel: Panel) {
    let wanted = Memo::new(move |_| (panel.query.get(), panel.app.find_options.get(), panel.kind.get()));
    let debounce = Debounce::new(180);
    Effect::new(move || {
        let now = wanted.get();
        panel.hits.set(Vec::new());
        panel.selected.set(0);
        panel.copied.set(None);
        if now.0.is_empty() {
            debounce.cancel();
            return panel.state.set(State::Done);
        }
        panel.state.set(State::Searching);
        debounce.run(move || spawn_local(search(panel, wanted, now)));
    });
}

async fn search(panel: Panel, wanted: Memo<Wanted>, now: Wanted) {
    let Some(project) = panel.app.project() else { return };
    panel.app.save_all_notes().await;
    let (query, options, kind) = now.clone();
    let mut stages = VecDeque::from(SearchStage::all(kind));
    let mut scans: Vec<Scan> = Vec::new();
    let mut from = 0;
    while let Some(stage) = stages.pop_front() {
        let is_scan = matches!(stage, SearchStage::Scan(_));
        let request = SearchRequest { query: query.clone(), options, kind, stage, from };
        let result = project.search(&request).await;
        // Only the answer to the latest question counts, and only while the panel is open.
        if wanted.try_with_untracked(|wanted| *wanted == now) != Some(true) {
            return;
        }
        from = 0;
        match result {
            Ok(found) => {
                // The rest of this step comes next.
                if let Some(next) = found.next {
                    from = next;
                    stages.push_front(request.stage);
                }
                scans.extend(found.scans);
                if !found.hits.is_empty() {
                    let new = found.hits.into_iter().map(Arc::new);
                    panel.hits.update(|hits| {
                        hits.extend(new);
                        hits.truncate(MOST_HITS);
                    });
                }
            }
            // One picture that nobody can read does not matter.
            Err(_) if is_scan => {}
            Err(error) => {
                let is_invalid = error.code == ErrorCode::Invalid;
                panel.state.set(if is_invalid { State::Invalid } else { State::Done });
                if !is_invalid {
                    panel.app.report(error);
                }
                return;
            }
        }
        if panel.hits.with_untracked(Vec::len) >= MOST_HITS {
            return panel.state.set(State::Done);
        }
        if stages.is_empty() {
            stages.extend(SearchStage::of_scans(std::mem::take(&mut scans)));
        }
    }
    panel.state.set(State::Done);
}
