//! The names that types refer to and declarations are looked up by, interned: texts one after another in one buffer.

use crate::shared::{Layer, Shared};
use hashbrown::HashTable;
use rustc_hash::FxBuildHasher;
use std::hash::BuildHasher;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NameId(u32);

impl NameId {
    /// Returns the index of this name, which `from_index` takes back.
    pub fn index(self) -> u32 {
        self.0
    }

    /// Returns the name of index `index`.
    pub fn from_index(index: u32) -> NameId {
        NameId(index)
    }
}

/// The interned names, shared with forks (ADR 0147).
#[derive(Default)]
pub struct NameTable {
    table: Shared<NameLayer>,
}

/// The names of the base or those added on top of it, by their index there.
#[derive(Clone)]
struct NameLayer {
    buf: String,
    /// Where each name's text starts in `buf`, then where the last one ends.
    bounds: Vec<u32>,
    ids: HashTable<u32>,
}

impl Default for NameLayer {
    fn default() -> Self {
        NameLayer { buf: String::new(), bounds: vec![0], ids: HashTable::new() }
    }
}

impl Layer for NameLayer {
    #[inline]
    fn count(&self) -> u32 {
        self.bounds.len() as u32 - 1
    }

    fn absorb(&mut self, above: Self) {
        for i in 0..above.count() {
            let text = text_of(&above.buf, &above.bounds, i);
            self.buf.push_str(text);
            self.enter_last(hash(text));
        }
    }
}

fn hash(text: &str) -> u64 {
    FxBuildHasher.hash_one(text)
}

fn text_of<'a>(buf: &'a str, bounds: &[u32], index: u32) -> &'a str {
    &buf[bounds[index as usize] as usize..bounds[index as usize + 1] as usize]
}

impl NameLayer {
    /// The index of the name of `text`, of hash `h`, if this layer has it.
    #[inline]
    fn find(&self, h: u64, text: &str) -> Option<u32> {
        self.ids.find(h, |&i| text_of(&self.buf, &self.bounds, i) == text).copied()
    }

    /// Enters the text after the last name in `buf`, of hash `h`, as a new name.
    fn enter_last(&mut self, h: u64) {
        let NameLayer { buf, bounds, ids } = self;
        let index = u32::try_from(bounds.len() - 1).expect("fewer than 2^32 names");
        bounds.push(u32::try_from(buf.len()).expect("names of fewer than 4 GiB"));
        ids.insert_unique(h, index, |&i| hash(text_of(buf, bounds, i)));
    }
}

impl NameTable {
    /// Returns the id of the name of `text`, adding it when it is new.
    pub fn intern(&mut self, text: &str) -> NameId {
        let h = hash(text);
        if let Some(id) = self.table.find(|layer, first| Some(NameId(first + layer.find(h, text)?))) {
            return id;
        }
        let id = NameId(self.table.next_id());
        let top = self.table.top();
        top.buf.push_str(text);
        top.enter_last(h);
        id
    }

    /// Interns the text of `head` followed by `tail` without building it apart while no fork
    /// shares the names.
    pub fn intern_joined(&mut self, head: &str, tail: &str) -> NameId {
        let Some(base) = self.table.unique_base() else {
            return self.intern(&[head, tail].concat());
        };
        let start = base.buf.len();
        base.buf.push_str(head);
        base.buf.push_str(tail);
        let h = hash(&base.buf[start..]);
        if let Some(index) = base.find(h, &base.buf[start..]) {
            base.buf.truncate(start);
            return NameId(index);
        }
        let id = NameId(base.count());
        base.enter_last(h);
        id
    }

    /// The text of name `name`.
    #[inline]
    pub fn get(&self, name: NameId) -> &str {
        self.table.get(name.0, |layer, index| text_of(&layer.buf, &layer.bounds, index))
    }

    /// Returns a fork that sees the names so far and keeps its own.
    pub fn fork(&self) -> NameTable {
        NameTable { table: self.table.fork() }
    }
}

#[cfg(test)]
mod tests {
    use super::NameTable;

    #[test]
    fn interning_is_injective() {
        let mut names = NameTable::default();
        let (a, b, e) = (names.intern("a"), names.intern("b"), names.intern(""));
        assert_eq!((names.intern("a"), names.intern("b"), names.intern("")), (a, b, e));
        assert_ne!(a, b);
        assert_eq!((names.get(a), names.get(b), names.get(e)), ("a", "b", ""));
    }

    #[test]
    fn joined_names_are_those_of_their_text() {
        let mut names = NameTable::default();
        let c = names.intern("C$");
        assert_eq!(names.intern_joined("C", "$"), c);
        let d = names.intern_joined("D", "$");
        assert_eq!((names.intern("D$"), names.get(d), names.get(c)), (d, "D$", "C$"));
        assert_eq!(names.intern_joined("C", "$"), c);
    }

    #[test]
    fn a_fork_sees_the_base_and_keeps_its_names() {
        let mut base = NameTable::default();
        let a = base.intern("a");
        let mut fork = base.fork();
        assert_eq!((fork.intern("a"), fork.intern_joined("", "a")), (a, a));
        let b = fork.intern_joined("b", "$");
        assert_eq!(fork.intern("b$"), b);
        assert_eq!((fork.get(a), fork.get(b)), ("a", "b$"));
        drop(fork);
        let c = base.intern("c");
        assert_eq!((c, base.get(c), base.get(a)), (b, "c", "a"));
    }
}
