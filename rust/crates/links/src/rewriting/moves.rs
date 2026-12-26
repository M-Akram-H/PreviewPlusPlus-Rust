//! What was renamed and moved.

use model::file::{below, file_name};

/// Files and folders that have another path now, oldest first. All paths begin at the same folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves(Vec<(String, String)>);

impl Moves {
    pub fn push(&mut self, from: impl Into<String>, to: impl Into<String>) {
        self.0.push((from.into(), to.into()));
    }

    /// Where a path from before the moves is now.
    pub(super) fn now(&self, path: &str) -> String {
        self.0.iter().fold(path.to_owned(), |path, (from, to)| moved(path, from, to))
    }

    /// Where a path was before the moves.
    pub(super) fn before(&self, path: &str) -> String {
        self.0.iter().rev().fold(path.to_owned(), |path, (from, to)| moved(path, to, from))
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().flat_map(|(from, to)| [file_name(from), file_name(to)])
    }
}

impl<A: Into<String>, B: Into<String>> FromIterator<(A, B)> for Moves {
    fn from_iter<T: IntoIterator<Item = (A, B)>>(moves: T) -> Self {
        Self(moves.into_iter().map(|(from, to)| (from.into(), to.into())).collect())
    }
}

fn moved(path: String, from: &str, to: &str) -> String {
    match below(&path, from) {
        Some(rest) => format!("{to}{rest}"),
        None => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_files_there_and_back() {
        let moves: Moves =
            [("Work", "Job"), ("Job/Plan.md", "Plan.md"), ("Workshop.md", "Shop.md")].into_iter().collect();
        for (before, now) in [
            ("Work/Plan.md", "Plan.md"),
            ("Work/a/b.md", "Job/a/b.md"),
            ("Workshop.md", "Shop.md"),
            ("Workers.md", "Workers.md"),
        ] {
            assert_eq!(moves.now(before), now);
            assert_eq!(moves.before(now), before);
        }
    }
}
