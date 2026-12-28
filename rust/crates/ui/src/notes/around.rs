//! Signs that go around selected words, each pair with a shortcut of its own.
//!
//! Typing such a sign still takes the place of the selection, as in every other app.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signs {
    Dollars,
    Quotes,
    SingleQuotes,
    CurlyBrackets,
    SquareBrackets,
    Parentheses,
}

impl Signs {
    /// What goes in front of the words, and what behind them.
    pub const fn pair(self) -> (&'static str, &'static str) {
        match self {
            Self::Dollars => ("$", "$"),
            Self::Quotes => ("\"", "\""),
            Self::SingleQuotes => ("'", "'"),
            Self::CurlyBrackets => ("{", "}"),
            Self::SquareBrackets => ("[", "]"),
            Self::Parentheses => ("(", ")"),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dollars => "Dollar Signs",
            Self::Quotes => "Quotes",
            Self::SingleQuotes => "Single Quotes",
            Self::CurlyBrackets => "Curly Brackets",
            Self::SquareBrackets => "Square Brackets",
            Self::Parentheses => "Parentheses",
        }
    }

    /// The label with a picture of it, for menus.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Dollars => "Dollar Signs $…$",
            Self::Quotes => "Quotes \"…\"",
            Self::SingleQuotes => "Single Quotes '…'",
            Self::CurlyBrackets => "Curly Brackets {…}",
            Self::SquareBrackets => "Square Brackets […]",
            Self::Parentheses => "Parentheses (…)",
        }
    }
}
