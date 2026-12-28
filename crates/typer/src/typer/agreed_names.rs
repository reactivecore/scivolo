//! The order of a unit's `$N$` and accessor names agreed between the processes that compile it (ADR 0158).

use super::Typer;
use super::unique_names::Met;
use crate::inlining::SUSPENDED;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::fmt::Write;
use syntax::ast::Span;
use syntax::config::{FileGroup, NamesExchange};
use syntax::names::{ForcedKey, Name, PrefixHash};

/// A `$N$` name or the one of a passing inline accessor as every process knows it: its file, then
/// the number parsing gave it, or for one the typer made its offset and its index among the names
/// of the file made there, for an accessor followed by its counter (`Met::counter`).
type Key = (usize, String);

/// What starts, in place of a name, the hash of a prefix of other fresh names and that of the names
/// of it made in a file while another one was typed.
const FORCED: char = '=';

impl Typer<'_> {
    /// Numbers the names other files see as one process does, if this one leaves bodies out.
    pub fn agree_on_names(&mut self, group: Option<FileGroup>, exchange: Option<NamesExchange>) {
        if group.is_none_or(|g| g.all_bodies) {
            return;
        }
        self.suspend_left_out_references();
        if let Some(exchange) = exchange {
            self.agree_on_uniques(exchange);
        }
    }

    /// Puts the `$N$` and accessor names met into the order one process meets them in, so that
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
                let counter = key.1.split_once('/').and_then(|(_, c)| u64::from_str_radix(c, 16).ok());
                let name = local.get(key).copied();
                order.met.push(Met { file: key.0, counter: counter.unwrap_or(0), name, at: 0 });
            }
        }
    }

    /// Suspends each file of this process's group whose fresh names other than `$N$`, as `x$proxy1`,
    /// were made in another order than in one process: a body of it was typed for a file whose
    /// bodies are left out here, which `forced`, told by that file's process, shows. Names of a
    /// prefix no output reads in the file may differ.
    fn suspend_reordered_files(&mut self, forced: &[Told]) {
        let own = |file: &usize| self.files.stubbed.binary_search(file).is_err();
        let mine: BTreeSet<Told> = (self.fresh.forced_hashes().into_iter())
            .map(|(k, hash)| Told { slot: k.typing, key: (k.file, forced_word(k.prefix, hash)) })
            .collect();
        let all: BTreeSet<Told> = forced.iter().cloned().collect();
        let read = |t: &Told| forced_prefix(&t.key.1).is_none_or(|p| self.fresh.is_read(t.key.0, p));
        let files: BTreeSet<usize> =
            mine.symmetric_difference(&all).filter(|t| read(t)).map(|t| t.key.0).filter(own).collect();
        for file in files {
            self.unsupported_at(Span::at(self.files.start(file)), SUSPENDED);
        }
    }

    /// Determines the key of each name met.
    fn unique_keys(&self) -> Vec<Key> {
        let mut made_at: FxHashMap<(usize, u32), usize> = FxHashMap::default();
        let key = |m: &Met| {
            let name = m.name.expect("a name met here");
            if self.fresh.uniques.is_parsed(name) {
                return (m.file, self.text(name).trim_matches('$').to_owned());
            }
            let nth = made_at.entry((m.file, m.at)).or_default();
            *nth += 1;
            match m.counter {
                0 => (m.file, format!("{}.{nth}", m.at)),
                counter => (m.file, format!("{}.{nth}/{counter:x}", m.at)),
            }
        };
        self.syms.uniques.met.iter().map(key).collect()
    }

    /// Writes, separated by spaces, `SLOT:FILE:NAME` for each name of `keys` met while the file
    /// `SLOT` of this process's group was typed, and for those of its files met after all files;
    /// and `SLOT:FILE:=PREFIX.HASH` for the other names of each prefix made in `FILE` while its file
    /// `SLOT` was typed.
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
        for (ForcedKey { typing: slot, file, prefix }, hash) in self.fresh.forced_hashes() {
            if owned(slot) {
                write!(told, " {slot}:{file}:{}", forced_word(prefix, hash)).expect("writing to a string");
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

/// Writes `FORCED`, the hash `prefix` of a prefix and the hash `names` of the names made of it.
fn forced_word(prefix: PrefixHash, names: u64) -> String {
    format!("{FORCED}{prefix:x}.{names:x}")
}

/// Reads the hash of the prefix out of `word`, made by `forced_word`.
fn forced_prefix(word: &str) -> Option<PrefixHash> {
    let (prefix, _) = word.strip_prefix(FORCED)?.split_once('.')?;
    PrefixHash::from_str_radix(prefix, 16).ok()
}

/// Reads a word of `Typer::told_names`.
fn read_told(word: &str) -> Option<Told> {
    let (slot, key) = word.split_once(':')?;
    let (file, name) = key.split_once(':')?;
    Some(Told { slot: slot.parse().ok()?, key: (file.parse().ok()?, name.to_owned()) })
}
