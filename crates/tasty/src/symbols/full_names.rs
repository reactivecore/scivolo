//! The qualified names of symbols, and comparing one with a text without building it.

use super::{SymbolId, Universe};

impl Universe {
    /// The qualified name of `id`, e.g. `scala.collection.immutable.List`.
    pub fn full_name(&self, id: SymbolId) -> String {
        let mut name = String::with_capacity(self.full_name_len(id));
        self.push_full_name(id, &mut name);
        name
    }

    /// Appends the qualified name of `id` to `out`.
    pub fn push_full_name(&self, id: SymbolId, out: &mut String) {
        if let Some(o) = self.symbol(id).owner.filter(|&o| o != self.root()) {
            self.push_full_name(o, out);
            out.push('.');
        }
        out.push_str(&self.symbol(id).name);
    }

    /// Counts the bytes of the qualified name of `id`.
    pub fn full_name_len(&self, id: SymbolId) -> usize {
        let mut len = self.symbol(id).name.len();
        let mut s = id;
        while let Some(o) = self.symbol(s).owner.filter(|&o| o != self.root()) {
            len += self.symbol(o).name.len() + 1;
            s = o;
        }
        len
    }

    /// Determines whether `full_name(s)` is `full`.
    pub fn has_full_name(&self, mut s: SymbolId, full: &str) -> bool {
        let mut rest = full;
        loop {
            let Some(prefix) = rest.strip_suffix(self.symbol(s).name.as_str()) else { return false };
            match self.symbol(s).owner.filter(|&o| o != self.root()) {
                Some(o) => {
                    let Some(prefix) = prefix.strip_suffix('.') else { return false };
                    rest = prefix;
                    s = o;
                }
                None => return prefix.is_empty(),
            }
        }
    }

    /// Determines whether `full_name(s)` starts with `prefix`.
    pub fn full_name_starts_with(&self, s: SymbolId, prefix: &str) -> bool {
        self.after_full_name(s, prefix) == Some("")
    }

    /// What remains of `prefix` after `full_name(s)`: empty once the name covers it, none where
    /// they differ.
    fn after_full_name<'p>(&self, s: SymbolId, prefix: &'p str) -> Option<&'p str> {
        let rest = match self.symbol(s).owner.filter(|&o| o != self.root()) {
            Some(o) => match self.after_full_name(o, prefix)? {
                "" => return Some(""),
                rest => rest.strip_prefix('.')?,
            },
            None => prefix,
        };
        let name = self.symbol(s).name.as_str();
        match rest.len() <= name.len() {
            true => name.starts_with(rest).then_some(""),
            false => rest.strip_prefix(name),
        }
    }
}
