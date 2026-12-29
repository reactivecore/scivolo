//! The names that types refer to and declarations are looked up by, interned: texts one after another in one buffer.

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

/// The interned names.
pub struct NameTable {
    buf: String,
    /// Where each name's text starts in `buf`, then where the last one ends.
    bounds: Vec<u32>,
    ids: HashTable<u32>,
}

impl Default for NameTable {
    fn default() -> Self {
        NameTable { buf: String::new(), bounds: vec![0], ids: HashTable::new() }
    }
}

fn hash(text: &str) -> u64 {
    FxBuildHasher.hash_one(text)
}

fn text_of<'a>(buf: &'a str, bounds: &[u32], id: u32) -> &'a str {
    &buf[bounds[id as usize] as usize..bounds[id as usize + 1] as usize]
}

impl NameTable {
    /// Returns the id of the name of `text`, adding it when it is new.
    pub fn intern(&mut self, text: &str) -> NameId {
        let h = hash(text);
        let NameTable { buf, bounds, ids } = self;
        if let Some(&id) = ids.find(h, |&id| text_of(buf, bounds, id) == text) {
            return NameId(id);
        }
        buf.push_str(text);
        self.enter_last(h)
    }

    /// Interns the text of `head` followed by `tail` without building it apart.
    pub fn intern_joined(&mut self, head: &str, tail: &str) -> NameId {
        let NameTable { buf, bounds, ids } = self;
        let start = buf.len();
        buf.push_str(head);
        buf.push_str(tail);
        let h = hash(&buf[start..]);
        if let Some(&id) = ids.find(h, |&id| text_of(buf, bounds, id) == &buf[start..]) {
            buf.truncate(start);
            return NameId(id);
        }
        self.enter_last(h)
    }

    /// Enters the text after the last name in `buf`, of hash `h`, as a new name.
    fn enter_last(&mut self, h: u64) -> NameId {
        let NameTable { buf, bounds, ids } = self;
        let id = u32::try_from(bounds.len() - 1).expect("fewer than 2^32 names");
        bounds.push(u32::try_from(buf.len()).expect("names of fewer than 4 GiB"));
        ids.insert_unique(h, id, |&id| hash(text_of(buf, bounds, id)));
        NameId(id)
    }

    /// The text of name `name`.
    #[inline]
    pub fn get(&self, name: NameId) -> &str {
        text_of(&self.buf, &self.bounds, name.0)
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
}
