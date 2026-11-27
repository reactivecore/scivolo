//! Tables a universe shares with its forks (ADR 0147): the base behind an `Arc`, written in place
//! while no fork holds it and copied on the first change otherwise, and the entries added while it
//! is shared, with ids from its count on.

use std::sync::Arc;

/// The entries of a `Shared` table's base, or those added on top of it.
pub trait Layer: Clone + Default {
    /// The number of entries this layer holds.
    fn count(&self) -> u32;

    /// Whether this layer holds an entry at `index`.
    fn holds(&self, index: u32) -> bool;

    /// Whether this layer holds nothing.
    fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Appends the entries of `above`, those added on top of this layer.
    fn absorb(&mut self, above: Self);
}

impl<T: Clone> Layer for Vec<T> {
    fn count(&self) -> u32 {
        self.len() as u32
    }

    #[inline]
    fn holds(&self, index: u32) -> bool {
        (index as usize) < self.len()
    }

    fn absorb(&mut self, above: Self) {
        self.extend(above);
    }
}

/// A table that forks share: the base, and the entries added while a fork shares it.
#[derive(Clone, Default)]
pub struct Shared<L> {
    base: Arc<L>,
    /// The entries added while `base` was shared, with ids from its count on.
    added: L,
}

impl<L: Layer> Shared<L> {
    /// The id the next entry gets.
    #[inline]
    pub fn next_id(&self) -> u32 {
        self.base.count() + self.added.count()
    }

    /// Reads entry `id` with `read`, which takes a layer and an index it holds.
    #[inline]
    pub fn get<'a, T: ?Sized>(&'a self, id: u32, read: impl Fn(&'a L, u32) -> &'a T) -> &'a T {
        if self.base.holds(id) {
            return read(&self.base, id);
        }
        std::hint::cold_path();
        let index = id.wrapping_sub(self.base.count());
        if !self.added.holds(index) {
            missing(id);
        }
        read(&self.added, index)
    }

    /// Finds an entry with `find`, which takes a layer and the id of its first entry; the base
    /// first.
    #[inline]
    pub fn find<R>(&self, find: impl Fn(&L, u32) -> Option<R>) -> Option<R> {
        match find(&self.base, 0) {
            Some(found) => Some(found),
            None if self.added.is_empty() => None,
            None => find(&self.added, self.base.count()),
        }
    }

    /// Returns the base to change while no fork shares it, after taking in the entries added
    /// meanwhile.
    #[inline]
    pub fn unique_base(&mut self) -> Option<&mut L> {
        let base = Arc::get_mut(&mut self.base)?;
        if !self.added.is_empty() {
            base.absorb(std::mem::take(&mut self.added));
        }
        Some(base)
    }

    /// Returns the layer that takes new entries: the base while no fork shares it, else the
    /// added entries.
    #[inline]
    pub fn top(&mut self) -> &mut L {
        match Arc::get_mut(&mut self.base) {
            Some(base) => {
                if !self.added.is_empty() {
                    base.absorb(std::mem::take(&mut self.added));
                }
                base
            }
            None => &mut self.added,
        }
    }

    /// Returns entry `id` to change with `write`, which takes a layer and the index there: an
    /// added entry in place, any other in the base, copied first while a fork shares it.
    #[inline]
    pub fn get_mut<T: ?Sized>(&mut self, id: u32, write: impl Fn(&mut L, u32) -> &mut T) -> &mut T {
        let below = self.base.count();
        if id >= below && Arc::get_mut(&mut self.base).is_none() {
            return write(&mut self.added, id - below);
        }
        let base = Arc::make_mut(&mut self.base);
        if !self.added.is_empty() {
            base.absorb(std::mem::take(&mut self.added));
        }
        write(base, id)
    }

    /// Returns a fork: a table on the same base that sees all entries so far and keeps the ones
    /// it adds or changes. Two forks, or a fork and this table, give their new entries the same
    /// ids, so an id of one must never reach the other.
    pub fn fork(&self) -> Self {
        self.clone()
    }
}

/// Panics on the id `id` that a table lacks.
#[cold]
#[inline(never)]
fn missing(id: u32) -> ! {
    panic!("no entry {id} in the table")
}

#[cfg(test)]
mod tests {
    use super::Shared;

    fn push(t: &mut Shared<Vec<&'static str>>, s: &'static str) -> u32 {
        let id = t.next_id();
        t.top().push(s);
        id
    }

    fn get<'a>(t: &'a Shared<Vec<&'static str>>, id: u32) -> &'a str {
        t.get::<&str>(id, |layer, i| &layer[i as usize])
    }

    #[test]
    fn forks_see_the_base_and_keep_their_entries() {
        let mut base = Shared::default();
        let a = push(&mut base, "a");
        let mut f = base.fork();
        let mut g = base.fork();
        let (b, c) = (push(&mut f, "b"), push(&mut g, "c"));
        assert_eq!((get(&f, a), get(&f, b), get(&g, a), get(&g, c)), ("a", "b", "a", "c"));
        assert_eq!(b, c, "each fork's ids start above the base");
        drop(f);
        assert_eq!((base.next_id(), get(&base, a)), (1, "a"));
        let d = push(&mut base, "d");
        assert_eq!((d, get(&base, d), get(&g, c), g.next_id()), (1, "d", "c", 2));
    }

    #[test]
    fn a_change_copies_the_shared_base_and_keeps_the_added_entries_in_place() {
        let mut base = Shared::default();
        let a = push(&mut base, "a");
        let mut fork = base.fork();
        let b = push(&mut fork, "b");
        *fork.get_mut(b, |l, i| &mut l[i as usize]) = "b!";
        assert!(fork.unique_base().is_none(), "changing an added entry copies nothing");
        *fork.get_mut(a, |l, i| &mut l[i as usize]) = "a!";
        assert_eq!((get(&fork, a), get(&fork, b), get(&base, a)), ("a!", "b!", "a"));
        assert_eq!(fork.unique_base().map(|l| l.len()), Some(2), "the copy holds the added entries");
    }

    #[test]
    fn the_base_writes_in_place_again_once_its_forks_are_dropped() {
        let mut base = Shared::default();
        let a = push(&mut base, "a");
        let fork = base.fork();
        let b = push(&mut base, "b");
        assert_eq!((base.added.len(), fork.next_id()), (1, 1));
        drop(fork);

        let c = push(&mut base, "c");
        assert!(base.added.is_empty());
        assert_eq!((get(&base, a), get(&base, b), get(&base, c)), ("a", "b", "c"));
    }
}
