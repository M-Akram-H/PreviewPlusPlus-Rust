//! Looking at many files at once.

use std::{
    num::NonZero,
    sync::{Mutex, PoisonError},
    thread,
};

/// Calls `look` for the items, one after the other or several at once, until `goes_on` says no for the first time.
/// It is asked with the number of items that have been given out. The answers come in the order of the items.
pub fn in_parallel<T: Sync, R: Send>(
    items: &[T],
    goes_on: impl Fn(usize) -> bool + Sync,
    look: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    // Asked and counted in one step, so that no item in between is left out.
    let next = Mutex::new((0, true));
    let take = || {
        let mut next = next.lock().unwrap_or_else(PoisonError::into_inner);
        let (index, goes) = *next;
        *next = (index + 1, goes && goes_on(index));
        next.1.then_some(index).and_then(|index| Some((index, items.get(index)?)))
    };
    let answers: Mutex<Vec<(usize, R)>> = Mutex::default();
    let workers = thread::available_parallelism().map_or(2, NonZero::get).min(items.len());
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((index, item)) = take() {
                    let answer = look(item);
                    answers.lock().unwrap_or_else(PoisonError::into_inner).push((index, answer));
                }
            });
        }
    });
    let mut answers = answers.into_inner().unwrap_or_else(PoisonError::into_inner);
    answers.sort_by_key(|(index, _)| *index);
    answers.into_iter().map(|(_, answer)| answer).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_come_in_order_and_without_gaps() {
        let items: Vec<usize> = (0..100).collect();
        assert_eq!(in_parallel(&items, |_| true, |item| item * 2), (0..200).step_by(2).collect::<Vec<_>>());
        assert_eq!(in_parallel(&items, |given| given < 7, |item| *item), (0..7).collect::<Vec<_>>());
        assert_eq!(in_parallel(&[], |_| true, |item: &usize| *item), Vec::<usize>::new());
    }
}
