//! A tab leaves for another window, or comes from one
//! (Swift: WorkspaceSessionController+TabTransfer.swift, TabStripDragController+Windows.swift).

use super::{Pane, Session, Slot, Tab};
use uuid::Uuid;

/// The strip is at the upper edge, so a tab has to leave its window by a margin before it is pulled out.
const EXIT_MARGIN: f64 = 36.0;

/// Whether the pointer has pulled a tab out of a window of this size. Both are in pixels of the window.
pub fn is_pulled_out((x, y): (f64, f64), (width, height): (f64, f64)) -> bool {
    let is_near = |at: f64, end: f64| (-EXIT_MARGIN..=end + EXIT_MARGIN).contains(&at);
    !(is_near(x, width) && is_near(y, height))
}

/// The tab that one from another window would arrive before. `x` is where it is held along the strip.
pub fn arrival_index(x: f64, tabs: &[Slot]) -> usize {
    tabs.iter().filter(|tab| tab.center() < x).count()
}

impl Session {
    /// Takes a document out that goes on in another window. That is not a closing, so nothing leads back to it.
    pub fn take_out(&mut self, pane: Uuid) -> Option<Pane> {
        let index = self.place_of(pane)?;
        let taken = self.tabs[index].take(pane)?;
        if self.tabs[index].panes.is_empty() {
            let gone = self.tabs.remove(index);
            if self.active_tab == Some(gone.id) {
                self.active_tab = self.tabs.get(index).or(self.tabs.last()).map(|tab| tab.id);
            }
        }
        Some(taken)
    }

    /// Takes in a document from another window, in front of all others. It has a tab of its own that is not pinned.
    /// `wanted` is its place in the strip, `None` the last one.
    pub fn take_in(&mut self, pane: Pane, wanted: Option<usize>) {
        let tab = Tab::new(Pane { weight: 1.0, ..pane });
        let after_pinned = self.tabs.iter().take_while(|tab| tab.pinned).count();
        let index = wanted.unwrap_or(self.tabs.len()).clamp(after_pinned, self.tabs.len());
        self.active_tab = Some(tab.id);
        self.tabs.insert(index, tab);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        document::DocumentKind::{Markdown, Pdf},
        session::{ViewState, Zoom, slots},
    };

    fn session(names: &[&str]) -> Session {
        let mut session = Session::default();
        for name in names {
            session.open(name, Pdf);
        }
        session
    }

    fn names(session: &Session) -> Vec<String> {
        let names = |tab: &Tab| tab.panes.iter().map(|pane| pane.path.as_str()).collect::<Vec<_>>().join("+");
        session.tabs.iter().map(names).collect()
    }

    fn pane_of(session: &Session, path: &str) -> Uuid {
        session.panes().find(|pane| pane.path == path).unwrap().id
    }

    #[test]
    fn a_tab_is_pulled_out_only_past_the_margin() {
        let size = (800.0, 600.0);
        for inside in [(300.0, 300.0), (300.0, -35.0), (300.0, 635.0), (-36.0, 0.0)] {
            assert!(!is_pulled_out(inside, size), "{inside:?}");
        }
        for outside in [(300.0, -37.0), (300.0, 637.0), (-40.0, 300.0), (840.0, 300.0)] {
            assert!(is_pulled_out(outside, size), "{outside:?}");
        }
    }

    #[test]
    fn the_place_follows_the_middles_of_the_tabs() {
        // The last one is a split view, which counts as one.
        let tabs = slots([100.0, 100.0, 180.0], 0.0, 1.0);
        let index = |x| arrival_index(x, &tabs);
        assert_eq!([index(20.0), index(60.0), index(120.0), index(160.0), index(400.0)], [0, 1, 1, 2, 3]);
        assert_eq!(arrival_index(50.0, &[]), 0);
    }

    #[test]
    fn a_moved_tab_keeps_its_place_in_the_document() {
        let mut from = session(&["a", "b"]);
        let id = pane_of(&from, "a");
        let view = ViewState { page: 7, zoom: Some(Zoom::Scale(1.4)), dark_pages: Some(true), ..Default::default() };
        from.pane_mut(id).unwrap().view = view.clone();
        from.toggle_pin(from.tabs[0].id);
        let taken = from.take_out(id).unwrap();
        let mut to = session(&["c"]);
        to.take_in(Pane { path: "/study/a".into(), ..taken }, None);
        assert_eq!(names(&to), ["c", "/study/a"]);
        let (tab, pane) = (to.active().unwrap(), to.focused().unwrap());
        assert_eq!((pane.id, &pane.view, tab.pinned), (id, &view, false), "it arrives in front, and not pinned");
    }

    #[test]
    fn a_tab_arrives_after_the_pinned_ones() {
        let arrive = |wanted| {
            let mut to = session(&["a", "b", "c"]);
            to.toggle_pin(to.tabs[0].id);
            to.take_in(Pane::new("new", Markdown), wanted);
            names(&to).join(" ")
        };
        assert_eq!(arrive(Some(0)), "a new b c");
        assert_eq!(arrive(Some(2)), "a b new c");
        assert_eq!(arrive(Some(9)), "a b c new");
        assert_eq!(arrive(None), "a b c new");
    }

    #[test]
    fn leaving_is_not_closing() {
        let mut from = session(&["a", "b", "c"]);
        from.show(pane_of(&from, "b"));
        assert!(from.take_out(pane_of(&from, "b")).is_some());
        assert_eq!((names(&from).join(" ").as_str(), from.focused().unwrap().path.as_str()), ("a c", "c"));
        assert!(from.closed_tabs.is_empty(), "nothing leads back to it");
        // One behind does not change which is in front.
        from.take_out(pane_of(&from, "a"));
        assert_eq!(from.focused().unwrap().path, "c");
        from.take_out(pane_of(&from, "c"));
        assert_eq!((from.tabs.len(), from.active_tab), (0, None));
        assert_eq!(from.take_out(Uuid::new_v4()), None);
    }

    #[test]
    fn a_split_view_with_one_document_left_is_none() {
        let mut from = session(&["a", "b"]);
        from.open_beside("c", Pdf);
        from.take_out(pane_of(&from, "c"));
        assert_eq!((names(&from).join(" ").as_str(), from.focused().unwrap().path.as_str()), ("a b", "b"));
        assert!(!from.active().unwrap().is_split());
    }
}
