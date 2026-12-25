//! PURE: the processes of Linux from their parents down (SPEC-0032 §3.5, rule 7).

use super::place::Walk;

/// The children of each process, so that nobody has to look at all processes to
/// find what one has started.
pub struct Below {
    children: Vec<Vec<usize>>,
    /// The place of each one by age.
    rank: Vec<usize>,
}

impl Below {
    pub fn new(walk: &Walk) -> Self {
        let order = walk.order();
        let mut children = vec![Vec::new(); order.len()];
        let mut rank = vec![0; order.len()];
        for (at, i) in order.into_iter().enumerate() {
            rank[i] = at;
            if let Some(parent) = walk.ancestors(i).next() {
                children[parent].push(i);
            }
        }
        Self { children, rank }
    }

    /// Oldest first.
    pub fn children(&self, i: usize) -> &[usize] {
        &self.children[i]
    }

    /// `first` and all below it, oldest first, but nothing below one that `ends`.
    pub fn all(&self, first: usize, ends: impl Fn(usize) -> bool) -> Vec<usize> {
        let mut found = vec![first];
        let mut next = 0;
        while let Some(&i) = found.get(next) {
            next += 1;
            if !ends(i) {
                found.extend(self.children(i));
            }
        }
        found.sort_unstable_by_key(|&i| self.rank[i]);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::place::Facts;
    use super::*;

    #[test]
    fn oldest_first_and_only_what_is_below() {
        // The pid, its parent and when it started.
        let facts = [
            (10, 1, 5),
            (11, 10, 9),
            (12, 10, 6),
            (13, 12, 7),
            (14, 13, 8),
            (15, 1, 5),
        ];
        let facts = facts.map(|(pid, ppid, start)| Facts {
            pid,
            ppid: Some(ppid),
            start,
            ours: true,
            window: false,
            name: String::new(),
            path: None,
        });
        let below = Below::new(&Walk::new(facts.iter()));
        assert_eq!(below.children(0), [2, 1]);
        assert_eq!(below.all(0, |_| false), [0, 2, 3, 4, 1]);
        assert_eq!(below.all(0, |i| i == 3), [0, 2, 3, 1]);
        assert_eq!(below.all(5, |_| false), [5]);
    }
}
