//! The Java release whose API the sources see (`-java-output-version`), and what of javalib it lacks.

use super::super::{Kind, SymbolId, Universe};
use super::descriptor_erasure;
use super::newer_api::{NEWER_API, NEWER_PARENTS, NewerApi};
use crate::tags::{PRIVATE, PRIVATEqualified};
use crate::types::{NameId, TypeId};

impl Universe {
    /// Makes the sources see the JDK API of Java release `release`, all if none, as dotty does under
    /// `-java-output-version`: javalib's classes and members a later release added (`NEWER_API`) are
    /// not found, `list.getFirst()` as `Thread.Builder` under 17. `ArrayList` still derives from
    /// javalib's `SequencedCollection`. Needs no JDK; a universe with one takes the members of
    /// top-level classes from its class files too (`set_jdk`).
    pub fn set_java_release(&mut self, release: Option<u16>) {
        self.loaders.java_release = release;
    }

    /// Determines whether `s`, a class, object, method or value of the library, is JDK API newer than
    /// the Java release of `set_java_release`, or a member of such a class.
    pub fn is_newer_api(&mut self, s: SymbolId) -> bool {
        let Some(release) = self.loaders.java_release else { return false };
        let class =
            if self.is_module(s) { self.module_class(s) } else { Some(s).filter(|&s| self.is_class(s)) };
        if let Some(c) = class {
            return self.is_newer_class(c, release);
        }
        let owner = self.symbol(s).owner.filter(|&o| self.is_class(o));
        let Some(owner) = owner.filter(|_| self.is_api_term(s)) else { return false };
        self.is_newer_class(owner, release) || self.is_newer_member(owner, s, release)
    }

    /// Determines whether `c` is a public top-level `java.*` or `javax.*` class (or object's class)
    /// of the library the JDK lacks, as JDK 17 `SequencedCollection`; without a readable JDK, whether
    /// it is newer than the Java release given, if one is (`is_newer_api`).
    pub fn jdk_lacks_class(&mut self, c: SymbolId) -> bool {
        if self.is_newer_api(c) {
            return true;
        }
        let s = self.symbol(c);
        let public = !s.flags.has(PRIVATE) && !s.flags.has(PRIVATEqualified);
        let top_level = public && s.owner.is_some_and(|o| self.symbol(o).kind == Kind::Package);
        let Some(name) = self.jdk_internal_name(c).filter(|_| top_level) else { return false };
        self.with_jdk(|jdk| jdk.is_readable() && !jdk.has_class(&name)).unwrap_or_default()
    }

    /// Removes the declarations of class `owner` named `name` that `is_newer_api` finds, each
    /// declaration checked once.
    pub fn hide_newer_api(&mut self, owner: SymbolId, name: NameId) {
        for d in self.named(owner, name).to_vec() {
            if self.loaders.newer_checked.insert(d) && self.is_newer_api(d) {
                self.unenter(d);
            }
        }
    }

    /// Removes from `parents`, those library class `c` declares, the ones a later release than that of
    /// `set_java_release` added, as `AutoCloseable` from `ExecutorService`'s under 17.
    pub fn drop_newer_parents(&mut self, c: SymbolId, parents: &mut Vec<TypeId>) {
        let Some(release) = self.loaders.java_release else { return };
        if self.symbol(c).tree.is_none() || !self.full_name_starts_with(c, "java") {
            return;
        }
        let full = self.full_name(c);
        for &(_, newer, _) in NEWER_PARENTS.iter().filter(|&&(c, _, since)| c == full && since > release) {
            parents.retain(|&p| self.class_symbol(p).is_none_or(|p| self.full_name(p) != newer));
        }
    }

    /// Whether library class `c` (an object's class for the statics) is of a later release.
    fn is_newer_class(&mut self, c: SymbolId, release: u16) -> bool {
        if self.symbol(c).tree.is_none() || !self.full_name_starts_with(c, "java") {
            return false;
        }
        let full = self.full_name(c);
        let class = full.strip_suffix('$').unwrap_or(&full);
        rows(class, "").iter().any(|r| r.since > release)
    }

    /// Whether member `m` of class `owner` is of a later release: a row of its name has its
    /// parameters' erasure, if it is a method.
    fn is_newer_member(&mut self, owner: SymbolId, m: SymbolId, release: u16) -> bool {
        if self.symbol(m).tree.is_none() || !self.full_name_starts_with(owner, "java") {
            return false;
        }
        let rows = rows(&self.full_name(owner), &self.symbol(m).name);
        if rows.is_empty() {
            return false;
        }
        let params = (self.symbol(m).kind == Kind::Def).then(|| self.erased_method(m).0);
        let declares = |r: &NewerApi| descriptor_erasure(r.descriptor).map(|(ps, _)| ps) == params;
        rows.iter().any(|r| r.since > release && declares(r))
    }
}

/// The rows of `NEWER_API` for the members `name` of class `owner`, for the class itself if empty.
fn rows(owner: &str, name: &str) -> &'static [NewerApi] {
    let start = NEWER_API.partition_point(|r| (r.owner, r.name) < (owner, name));
    let end = NEWER_API.partition_point(|r| (r.owner, r.name) <= (owner, name));
    &NEWER_API[start..end]
}
