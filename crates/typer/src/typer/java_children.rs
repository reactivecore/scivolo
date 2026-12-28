// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The children of Java classes as typing sees them: dotty seals an enum of a class file and adds
//! its `Child` annotations as it completes the enum's constants.

use super::{Refusal, Typer};
use crate::inlining::SUSPENDED;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::SymbolId;

/// The refusal of the constants of an enum of a class file first asked for after an earlier unit
/// of the universe.
const EARLIER_UNITS: Refusal = Refusal::gap("sum Mirror of a Java enum after an earlier unit of the session");

impl Typer<'_> {
    /// Lists the children of Java class `s` (dotty's `children`): the permitted subclasses and
    /// enum constants its class file or Java source gives it. For an enum of a jar or the JDK,
    /// the constants that the trees typed so far refer to first, in the order of their first
    /// reference, then the others in their order, which the first call fixes. `None` for a class
    /// that is neither a sealed Java class nor a Java enum; refuses a child not found, and the
    /// constants of an enum first asked for after an earlier unit of the universe.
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
        if !constants.is_empty() && self.u.typed_units() > 0 {
            return Some(Err(EARLIER_UNITS));
        }
        self.note_left_out_references(&constants);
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

    /// Tells whether `s` is an enum of a jar or the JDK that dotty has not sealed yet at this
    /// point of typing: none of its constants is referred to by the trees typed so far and its
    /// children were not asked for. Refuses an enum whose children were not asked for after an
    /// earlier unit of the universe.
    pub fn is_unsealed_java_enum(&mut self, s: SymbolId) -> Result<bool, Refusal> {
        if self.u.knows_children(s) {
            return Ok(false);
        }
        let Some(Ok(children)) = self.u.java_children(s) else { return Ok(false) };
        if self.is_java_source(s) {
            return Ok(false);
        }
        let constants: Vec<SymbolId> = children.into_iter().filter(|&c| !self.u.is_class(c)).collect();
        if !constants.is_empty() && self.u.typed_units() > 0 {
            return Err(EARLIER_UNITS);
        }
        self.note_left_out_references(&constants);
        Ok(!constants.is_empty() && self.referenced_among(&constants).is_empty())
    }

    /// Notes that this process asks what the bodies of all files refer to first among `constants`
    /// if a file whose bodies are left out names one of them.
    fn note_left_out_references(&mut self, constants: &[SymbolId]) {
        let names: Vec<&str> = constants.iter().map(|&c| self.u.symbol(c).name.as_str()).collect();
        let files = &self.files;
        let text = |&file: &usize| files.sources.get(file).map_or("", |(source, _)| source.text.as_str());
        let named = files.stubbed.iter().any(|file| names.iter().any(|name| text(file).contains(name)));
        self.files.needs_all_bodies |= named;
    }

    /// Suspends the process's files if it noted a question about left-out references: the run
    /// starts over with all bodies.
    pub fn suspend_left_out_references(&mut self) {
        let own = (0..=self.files.starts.len()).find(|file| self.files.stubbed.binary_search(file).is_err());
        if std::mem::take(&mut self.files.needs_all_bodies)
            && let Some(file) = own
        {
            self.unsupported_at(Span::at(self.files.start(file)), SUSPENDED);
        }
    }

    /// Notes dotty's erasure error E119 for the sum mirror at `at` of class `s` of a Java source
    /// with a companion, which dotty's mirror refers to as a value.
    pub fn check_java_source_sum_mirror(&mut self, s: SymbolId, at: Span) {
        if !self.is_java_source(s) || self.u.companion_module(s).is_none() {
            return;
        }
        let name = self.u.symbol(s).name.clone();
        let id = MessageId { code: ErrorMessageId::SymbolIsNotAValue, kind: "Type", explained: false };
        let msg = Message { text: format!("Java defined class {name} is not a value"), id: Some(id) };
        self.late.erasure.error_at(at.start(), at.end(), at.point(), msg);
    }

    /// Determines whether class `s` is declared in a Java source of the run.
    pub fn is_java_source(&mut self, s: SymbolId) -> bool {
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
