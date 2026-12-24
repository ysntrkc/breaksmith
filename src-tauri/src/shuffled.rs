//! Hands out everything in random order before anything comes twice.

use std::hash::{BuildHasher, RandomState};

pub struct Shuffled<T> {
    all: Vec<T>,
    left: Vec<T>,
}

impl<T: Clone> Shuffled<T> {
    pub fn new(all: Vec<T>) -> Self {
        Self { left: all.clone(), all }
    }

    pub fn next(&mut self) -> Option<T> {
        if self.left.is_empty() {
            self.left = self.all.clone();
        }
        if self.left.is_empty() {
            return None;
        }
        // Every RandomState is seeded differently, which is random enough for ideas.
        let random = RandomState::new().hash_one(0) as usize;
        Some(self.left.swap_remove(random % self.left.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_only_after_all() {
        let mut numbers = Shuffled::new((0..10).collect());
        for _ in 0..3 {
            let mut round: Vec<i32> = (0..10).filter_map(|_| numbers.next()).collect();
            round.sort();
            assert_eq!(round, (0..10).collect::<Vec<_>>());
        }
        assert_eq!(Shuffled::<i32>::new(vec![]).next(), None);
    }
}
