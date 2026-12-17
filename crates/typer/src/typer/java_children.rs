// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The children of Java classes as typing sees them: dotty seals an enum of a class file and adds
//! its `Child` annotations as it completes the enum's constants.

use super::{Refusal, Typer};
use crate::tpd::TNodeId;
use tasty::SymbolId;

impl Typer<'_> {
    /// Lists the children of Java class `s` (dotty's `children`): the permitted subclasses and
    /// enum constants its class file or Java source gives it. For an enum of a jar or the JDK,
    /// the constants that the trees typed so far refer to first, in the order of their first
    /// reference, then the others in their order, which the first call fixes. `None` for a class
    /// that is neither a sealed Java class nor a Java enum; refuses a child not found.
    pub fn java_children(&mut self, s: SymbolId) -> Option<Result<Vec<SymbolId>, Refusal>> {
        if self.u.knows_children(s) {
            return self.u.queried_children(s).map(Ok);
        }
        let children = match self.u.java_children(s)? {
            Ok(children) => children,
            Err(_) => return Some(Err(Refusal::gap("Java class with a child not found"))),
        };
        if self.is_java_source(s) {
            return Some(Ok(children));
        }
        let (constants, mut ordered): (Vec<SymbolId>, Vec<SymbolId>) =
            children.into_iter().partition(|&c| !self.u.is_class(c));
        let mut rest = constants.clone();
        for c in self.referenced_among(&constants) {
            rest.retain(|&r| r != c);
            ordered.push(c);
        }
        ordered.extend(rest);
        self.u.set_source_children(s, ordered.clone());
        self.u.queried_children(s);
        Some(Ok(ordered))
    }

    /// Whether `s` is an enum of a jar or the JDK that dotty has not sealed yet at this point of
    /// typing: none of its constants is referred to by the trees typed so far and its children
    /// were not asked for.
    pub fn is_unsealed_java_enum(&mut self, s: SymbolId) -> bool {
        if self.u.knows_children(s) {
            return false;
        }
        let Some(Ok(children)) = self.u.java_children(s) else { return false };
        if self.is_java_source(s) {
            return false;
        }
        let constants: Vec<SymbolId> = children.into_iter().filter(|&c| !self.u.is_class(c)).collect();
        !constants.is_empty() && self.referenced_among(&constants).is_empty()
    }

    /// Whether class `s` is declared in a Java source of the run.
    fn is_java_source(&mut self, s: SymbolId) -> bool {
        let internal = self.u.binary_name(s).replace('.', "/");
        self.u.java_sources().is_some_and(|sources| sources.declares(&internal))
    }

    /// Lists the symbols of `among` the typed trees refer to, in the order of their first
    /// reference.
    fn referenced_among(&self, among: &[SymbolId]) -> Vec<SymbolId> {
        let mut found = Vec::new();
        for id in (0..self.tpd.len()).map(TNodeId::new) {
            if let Some(s) = self.tpd.sym(id).filter(|s| among.contains(s) && !found.contains(s)) {
                found.push(s);
            }
        }
        found
    }
}
