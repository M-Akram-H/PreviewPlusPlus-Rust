//! Finds words in a text, with the options of the find bar.
//!
//! PDFs and notes share it, so that a search means the same in both
//! (Swift: DocumentSearch.swift).

mod relaxed;
mod template;

pub use relaxed::fold;

use model::search::FindOptions;
use regex::{Captures, Regex, RegexBuilder};
use relaxed::Relaxed;
use std::ops::Range;

/// Something to look for.
#[derive(Clone, Debug)]
pub struct Pattern {
    regex: Regex,
    options: FindOptions,
}

impl Pattern {
    /// `None` if there is nothing to look for. The error says what is wrong with a regular expression.
    pub fn new(query: &str, options: FindOptions) -> Result<Option<Self>, String> {
        let folded = if options.relaxed { fold(query) } else { query.to_owned() };
        let without_spaces = || folded.chars().filter(|char| !char.is_whitespace());
        let pattern = match options {
            FindOptions { regex: true, .. } => folded,
            FindOptions { relaxed: true, whole_word: true, .. } => {
                let letters: Vec<String> = without_spaces().map(|char| regex::escape(&char.to_string())).collect();
                letters.join(r"\s*")
            }
            FindOptions { relaxed: true, .. } => regex::escape(&without_spaces().collect::<String>()),
            _ => regex::escape(&folded),
        };
        if pattern.is_empty() {
            return Ok(None);
        }
        let pattern =
            if options.whole_word { format!(r"\b{{start-half}}(?:{pattern})\b{{end-half}}") } else { pattern };
        let regex = RegexBuilder::new(&pattern).case_insensitive(!options.match_case).build();
        match regex {
            Ok(regex) => Ok(Some(Self { regex, options })),
            Err(error) => Err(error.to_string().lines().last().unwrap_or_default().to_owned()),
        }
    }

    /// Exactly these words. In a regular expression their signs mean nothing else.
    pub fn plain(words: &str, options: FindOptions) -> String {
        if options.regex { regex::escape(words) } else { words.to_owned() }
    }

    /// Where it is, in bytes.
    pub fn ranges(&self, text: &str, limit: usize) -> Vec<Range<usize>> {
        let find = |text: &str| -> Vec<Range<usize>> {
            self.regex
                .find_iter(text)
                .map(|found| found.range())
                .filter(|range| !range.is_empty())
                .take(limit)
                .collect()
        };
        if !self.options.relaxed {
            return find(text);
        }
        let relaxed = self.relax(text);
        find(&relaxed.text).into_iter().map(|range| relaxed.origin(range)).collect()
    }

    /// Every match, with the text that takes its place. In a regular expression, `$1` stands for its first group.
    pub fn replacements(&self, text: &str, template: &str) -> Vec<(Range<usize>, String)> {
        if !self.options.regex {
            return self.ranges(text, usize::MAX).into_iter().map(|range| (range, template.to_owned())).collect();
        }
        let relaxed = self.options.relaxed.then(|| self.relax(text));
        let place = |range: Range<usize>| relaxed.as_ref().map_or(range.clone(), |relaxed| relaxed.origin(range));
        let replace = |found: Captures| {
            let whole = found.get(0).map(|whole| whole.range()).filter(|range| !range.is_empty())?;
            // The groups are read from the text as it is written, so accents survive.
            let group = |number| Some(&text[place(found.get(number)?.range())]);
            Some((place(whole), template::fill(template, found.len(), group)))
        };
        let searched = relaxed.as_ref().map_or(text, |relaxed| &relaxed.text);
        self.regex.captures_iter(searched).filter_map(replace).collect()
    }

    fn relax(&self, text: &str) -> Relaxed {
        Relaxed::new(text, !self.options.regex && !self.options.whole_word)
    }
}

/// How many times the very same words start within a part of the text, also inside of one another.
/// The page of a book counts them like that, because it knows nothing of patterns.
pub fn count_words(words: &str, text: &str, part: Range<usize>) -> usize {
    let step = words.chars().next().map_or(1, char::len_utf8);
    let (mut count, mut from) = (0, part.start);
    while let Some(at) = text.get(from..).and_then(|text| text.find(words)).map(|at| from + at)
        && at < part.end
    {
        count += 1;
        from = at + step;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(query: &str, options: FindOptions, text: &'a str) -> Vec<&'a str> {
        let pattern = Pattern::new(query, options).unwrap().unwrap();
        pattern.ranges(text, usize::MAX).into_iter().map(|range| &text[range]).collect()
    }

    /// Swift: DocumentSearchTests.testRelaxedMatchingPreservesOriginalUTF16Range
    #[test]
    fn relaxed_matching_ignores_accents_and_spaces() {
        let mut options = FindOptions { relaxed: true, ..FindOptions::default() };
        let text = "📝 Café\t au   lait\nCAFEAULAIT cafe\u{301}aulait";
        assert_eq!(found("cafe au lait", options, text), ["Café\t au   lait", "CAFEAULAIT", "cafe\u{301}aulait"]);
        options.whole_word = true;
        assert_eq!(found("cafe au lait", options, "café au laitier; caféaulait"), ["caféaulait"]);
    }

    /// Swift: DocumentSearchTests.testRegexCaseAndWordOptions
    #[test]
    fn regular_expressions_respect_case_and_words() {
        let options = FindOptions { whole_word: true, match_case: true, regex: true, relaxed: false };
        assert_eq!(found(r"sample\d+", options, "sample12 sample123a Sample2 sample9"), ["sample12", "sample9"]);
        assert!(Pattern::new("[", options).is_err());
    }

    fn replaced(query: &str, options: FindOptions, template: &str, text: &str) -> String {
        let pattern = Pattern::new(query, options).unwrap().unwrap();
        let mut text = text.to_owned();
        for (range, new) in pattern.replacements(&text.clone(), template).into_iter().rev() {
            text.replace_range(range, &new);
        }
        text
    }

    /// Swift: DocumentSearchTests.testReplacementsFillInGroups, testRelaxedReplacementsKeepTheTextAsWritten
    #[test]
    fn matches_are_replaced() {
        let plain = FindOptions::default();
        assert_eq!(replaced("cat", plain, "$1 dog", "Cat, cat"), "$1 dog, $1 dog", "only an expression has groups");
        let regex = FindOptions { regex: true, ..plain };
        assert_eq!(replaced(r"(\w+)@(\w+)", regex, "$2 at $1", "me@home you@work"), "home at me work at you");
        assert_eq!(replaced(r"(a)|b", regex, "[$1]", "ab"), "[a][]");
        let relaxed = FindOptions { relaxed: true, ..regex };
        assert_eq!(replaced(r"(cafe) (creme)", relaxed, "$2, $1", "Un Café crème."), "Un crème, Café.");
        assert_eq!(
            replaced("cafe creme", FindOptions { regex: false, ..relaxed }, "Tee", "Un Café  crème."),
            "Un Tee."
        );
    }

    #[test]
    fn words_can_be_looked_for_as_they_are() {
        let regex = FindOptions { regex: true, ..FindOptions::default() };
        assert_eq!(found(&Pattern::plain("a+(b)", regex), regex, "aab a+(b)"), ["a+(b)"]);
        assert_eq!(Pattern::plain("a+(b)", FindOptions::default()), "a+(b)");
    }

    /// Swift: PreviewEPUBTests.testRevealRequestCountsMatchesThatOverlap
    #[test]
    fn the_same_words_can_overlap() {
        let text = "no no no no no";
        for (start, count) in [(0, 0), (3, 1), (6, 2), (9, 3)] {
            assert_eq!(count_words("no no", text, 0..start), count);
        }
        assert_eq!(count_words("éé", "ééé é", 0..4), 2);
        assert_eq!(count_words("a", "", 0..0), 0);
    }

    #[test]
    fn plain_words_match_in_any_case() {
        assert_eq!(found("ÜBER.", FindOptions::default(), "Über. überall"), ["Über."]);
        assert!(Pattern::new("", FindOptions::default()).unwrap().is_none());
    }
}
