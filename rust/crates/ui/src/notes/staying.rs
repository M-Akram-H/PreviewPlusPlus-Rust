//! Where the cursor is after a text was exchanged for another one that is mostly the same.

/// The same place in `new`, if only a part of `old` in front of or behind `place` is different.
pub fn same_place(place: usize, old: &str, new: &str) -> usize {
    let shared = |pairs: &mut dyn Iterator<Item = (char, char)>| {
        pairs.take_while(|(old, new)| old == new).map(|(char, _)| char.len_utf8()).sum::<usize>()
    };
    let start = shared(&mut old.chars().zip(new.chars()));
    if place <= start {
        return place;
    }
    // What is shared at the start does not count again at the end.
    let room = old.len().min(new.len()) - start;
    let end = shared(&mut old.chars().rev().zip(new.chars().rev())).min(room);
    let is_behind = place >= old.len() - end;
    let place = if is_behind { place + new.len() - old.len() } else { place.min(new.len() - end) };
    new.floor_char_boundary(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` is the cursor.
    fn moved(old: &str, new: &str) -> String {
        let place = old.find('|').unwrap();
        let place = same_place(place, &old.replace('|', ""), new);
        format!("{}|{}", &new[..place], &new[place..])
    }

    #[test]
    fn the_cursor_stays_with_its_words() {
        assert_eq!(moved("see [[Old]] ü and| on", "see [[New name]] ü and on"), "see [[New name]] ü and| on");
        assert_eq!(moved("se|e [[Old]]", "see [[New name]]"), "se|e [[New name]]");
        assert_eq!(moved("[[Old name|]] x", "[[N]] x"), "[[N|]] x");
        assert_eq!(moved("aa|a", "aa"), "aa|");
        assert_eq!(moved("a|", ""), "|");
        assert_eq!(moved("gone|", "ü"), "ü|");
    }
}
