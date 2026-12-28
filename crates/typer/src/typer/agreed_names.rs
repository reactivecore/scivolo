//! The order of a unit's `$N$` names agreed between the processes that compile it (ADR 0158).

use super::Typer;
use super::unique_names::Met;
use crate::inlining::SUSPENDED;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::fmt::Write;
use syntax::ast::Span;
use syntax::config::{FileGroup, NamesExchange};
use syntax::names::Name;

/// A `$N$` name as every process knows it: its file, then the number parsing gave it, or for one
/// the typer made its offset and its index among the names of the file made there.
type Key = (usize, String);

/// What starts, in place of a name, the hash of the other fresh names made in a file while another
/// one was typed.
const FORCED: char = '=';

impl Typer<'_> {
    /// Numbers the names other files see as one process does, if this one leaves bodies out.
    pub fn agree_on_names(&mut self, group: Option<FileGroup>, exchange: Option<NamesExchange>) {
        if group.is_none_or(|g| g.all_bodies) {
            return;
        }
        self.suspend_numbered_accessors();
        self.suspend_left_out_references();
        if let Some(exchange) = exchange {
            self.agree_on_uniques(exchange);
        }
    }

    /// Puts the `$N$` names met into the order one process meets them in, so that
    /// `renumber_uniques` gives each its number there although this process typed only the bodies of
    /// its own files: a name met first while some file is typed is told by the process that types
    /// that file's bodies, as it types all that leads there. `exchange` tells the other processes
    /// what this one's files met and returns what all told, by file; without an answer, where some
    /// process refuses its files, the order stays.
    fn agree_on_uniques(&mut self, exchange: NamesExchange) {
        let keys = self.unique_keys();
        let Some(answer) = (exchange.0)(&self.told_names(&keys)) else { return };

        let (forced, told): (Vec<Told>, Vec<Told>) =
            answer.split_whitespace().filter_map(read_told).partition(|t| t.key.1.starts_with(FORCED));
        self.suspend_reordered_files(&forced);

        let order = &mut self.syms.uniques;
        let met = std::mem::take(&mut order.met);
        let indexed = order.typed_from.first().copied().unwrap_or(0);
        let local: FxHashMap<&Key, Name> =
            keys.iter().zip(&met).filter_map(|(k, m)| Some((k, m.name?))).collect();
        let mut seen: FxHashSet<&Key> = FxHashSet::default();
        for key in keys[..indexed].iter().chain(told.iter().map(|t| &t.key)).chain(&keys[indexed..]) {
            if seen.insert(key) {
                order.met.push(Met { file: key.0, name: local.get(key).copied(), at: 0 });
            }
        }
    }

    /// Suspends each file with several passing inline accessors of one name, `inline$x$i1` and
    /// `inline$x$i2`, which are numbered in the order the bodies of all files ask for them: the
    /// run starts over with all bodies.
    fn suspend_numbered_accessors(&mut self) {
        for span in std::mem::take(&mut self.accessors.numbered) {
            self.unsupported_at(span, SUSPENDED);
        }
    }

    /// Suspends each file of this process's group whose fresh names other than `$N$`, as `x$proxy1`,
    /// were made in another order than in one process: a body of it was typed for a file whose
    /// bodies are left out here, which `forced`, told by that file's process, shows.
    fn suspend_reordered_files(&mut self, forced: &[Told]) {
        let own = |file: &usize| self.files.stubbed.binary_search(file).is_err();
        let mine: BTreeSet<Told> = (self.fresh.forced_hashes().into_iter())
            .map(|((slot, file), hash)| Told { slot, key: (file, format!("{FORCED}{hash:x}")) })
            .collect();
        let all: BTreeSet<Told> = forced.iter().cloned().collect();
        let files: BTreeSet<usize> = mine.symmetric_difference(&all).map(|t| t.key.0).filter(own).collect();
        for file in files {
            self.unsupported_at(Span::at(self.files.start(file)), SUSPENDED);
        }
    }

    /// Determines the key of each `$N$` name met.
    fn unique_keys(&self) -> Vec<Key> {
        let mut made_at: FxHashMap<(usize, u32), usize> = FxHashMap::default();
        let key = |m: &Met| {
            let name = m.name.expect("a name met here");
            if self.fresh.uniques.is_parsed(name) {
                return (m.file, self.text(name).trim_matches('$').to_owned());
            }
            let nth = made_at.entry((m.file, m.at)).or_default();
            *nth += 1;
            (m.file, format!("{}.{nth}", m.at))
        };
        self.syms.uniques.met.iter().map(key).collect()
    }

    /// Writes, separated by spaces, `SLOT:FILE:NAME` for each name of `keys` met while the file
    /// `SLOT` of this process's group was typed, and for those of its files met after all files;
    /// and `SLOT:FILE:=HASH` for the other names made in `FILE` while its file `SLOT` was typed.
    fn told_names(&self, keys: &[Key]) -> String {
        let order = &self.syms.uniques;
        let owned = |file: usize| self.files.stubbed.binary_search(&file).is_err();
        let last = order.typed_from.len().saturating_sub(1);
        let mut told = String::new();
        for (slot, &from) in order.typed_from.iter().enumerate() {
            let to = order.typed_from.get(slot + 1).copied().unwrap_or(keys.len());
            for (file, name) in &keys[from..to] {
                if owned(if slot == last { *file } else { slot }) {
                    write!(told, " {slot}:{file}:{name}").expect("writing to a string");
                }
            }
        }
        for ((slot, file), hash) in self.fresh.forced_hashes() {
            if owned(slot) {
                write!(told, " {slot}:{file}:{FORCED}{hash:x}").expect("writing to a string");
            }
        }
        told
    }
}

/// A word of `Typer::told_names`: a name or hash and the file that was typed when it was met.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Told {
    slot: usize,
    key: Key,
}

/// Reads a word of `Typer::told_names`.
fn read_told(word: &str) -> Option<Told> {
    let (slot, key) = word.split_once(':')?;
    let (file, name) = key.split_once(':')?;
    Some(Told { slot: slot.parse().ok()?, key: (file.parse().ok()?, name.to_owned()) })
}
