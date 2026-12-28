//! Light or dark for one kind of document (Swift: DocumentAppearance.swift).

use crate::book::Theme;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentAppearance {
    AlwaysLight,
    /// As the rest of the app.
    #[default]
    FollowSystem,
    AlwaysDark,
}

impl DocumentAppearance {
    pub const ALL: [Self; 3] = [Self::AlwaysLight, Self::FollowSystem, Self::AlwaysDark];

    pub const fn label(self) -> &'static str {
        match self {
            Self::AlwaysLight => "Light",
            Self::FollowSystem => "System",
            Self::AlwaysDark => "Dark",
        }
    }

    /// Whether it is dark, whatever the app is. `None` follows the app.
    pub const fn fixed(self) -> Option<bool> {
        match self {
            Self::AlwaysLight => Some(false),
            Self::FollowSystem => None,
            Self::AlwaysDark => Some(true),
        }
    }

    pub fn is_dark(self, app_is_dark: bool) -> bool {
        self.fixed().unwrap_or(app_is_dark)
    }

    /// The theme that books get when this is chosen for them.
    pub const fn book_theme(self) -> Theme {
        match self {
            Self::AlwaysLight => Theme::Original,
            Self::FollowSystem => Theme::Auto,
            Self::AlwaysDark => Theme::Night,
        }
    }

    /// The choice that a theme of books amounts to.
    pub fn of_book_theme(theme: Theme) -> Self {
        match theme {
            Theme::Auto => Self::FollowSystem,
            theme if theme.palette(false).is_dark => Self::AlwaysDark,
            _ => Self::AlwaysLight,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: testBookThemesReadBackAsTheChoiceThatSetThem
    #[test]
    fn themes_of_books_read_back_as_the_choice_that_set_them() {
        for choice in DocumentAppearance::ALL {
            assert_eq!(DocumentAppearance::of_book_theme(choice.book_theme()), choice);
        }
        assert_eq!(DocumentAppearance::of_book_theme(Theme::Paper), DocumentAppearance::AlwaysLight);
        assert_eq!(DocumentAppearance::of_book_theme(Theme::Midnight), DocumentAppearance::AlwaysDark);
    }
}
