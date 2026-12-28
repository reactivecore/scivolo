// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//   compiler/src/dotty/tools/dotc/quoted/MacroExpansion.scala
//! The inline calls around the code being expanded, and the position a macro called there sees.

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T, map_traversed};
use syntax::ast::Span;
use tasty::FileId;

/// An inline call around the code being expanded, or the quote that code is written in.
#[derive(Clone, Copy, Debug)]
pub struct EnclosingCall {
    span: Span,
    /// The TASTy file of the quote it is written in, if known.
    file: Option<FileId>,
    /// Whether the code of an argument or of a tree without a call is around it, outside every
    /// call: dotty no longer knows the call in the user's file there.
    escaped: bool,
}

/// The position of a macro expansion outside the outermost inline call.
#[derive(Clone, Copy, Debug)]
pub struct EscapedExpansion {
    pub span: Span,
    /// The TASTy file whose source `span` is in; none for a source of the run or one not known.
    pub file: Option<FileId>,
}

impl Inlining<'_> {
    /// Runs `f` for the expansion of inline call or quote trace `call`, or, without one, for code
    /// inlined from outside the innermost call (dotty's `inlineContext`).
    pub fn within_call<R>(&mut self, call: Option<TNodeId>, f: impl FnOnce(&mut Self) -> R) -> R {
        match call {
            Some(call) => {
                let method = self.tpd.meth_part(call);
                self.enclosing.push(EnclosingCall {
                    span: self.tpd.span(call),
                    file: self.tpd.quote_source(method),
                    escaped: self.enclosing.is_empty() && self.outside_call,
                });
                let result = f(self);
                self.enclosing.pop();
                result
            }
            None => {
                let left = self.enclosing.pop();
                let outer = std::mem::replace(&mut self.outside_call, true);
                let result = f(self);
                self.outside_call = outer;
                self.enclosing.extend(left);
                result
            }
        }
    }

    /// Runs `f` for the child `c` of tree `t`: the expansion of an `Inlined` tree in its call.
    pub fn within_child<R>(&mut self, t: TNodeId, c: TNodeId, f: impl FnOnce(&mut Self) -> R) -> R {
        match *self.tpd.tree(t) {
            T::Inlined { call, expansion, .. } if expansion == c => self.within_call(call, f),
            _ => f(self),
        }
    }

    /// Unwraps the code of arguments in macro result `t` that is outside every inline call (the
    /// `inlinedNormalizer` of dotty's `Inliner.expandMacro`).
    pub fn normalized_result(&mut self, t: TNodeId) -> TNodeId {
        self.unwrapped_outside(t, self.enclosing.len())
    }

    /// `normalized_result` of tree `t` inside `calls` inline calls.
    fn unwrapped_outside(&mut self, t: TNodeId, calls: usize) -> TNodeId {
        let (expansion, inside) = match *self.tpd.tree(t) {
            T::Inlined { call: None, bindings, expansion } if bindings.is_empty() && calls == 0 => {
                return self.unwrapped_outside(expansion, calls);
            }
            T::Inlined { call: Some(_), expansion, .. } => (Some(expansion), calls + 1),
            T::Inlined { call: None, expansion, .. } => (Some(expansion), calls.saturating_sub(1)),
            _ => (None, calls),
        };
        map_traversed(self, t, &mut |i, c| {
            i.unwrapped_outside(c, if Some(c) == expansion { inside } else { calls })
        });
        t
    }

    /// Determines the position of a macro expanded here if it is not that of the outermost inline
    /// call: that of the outermost quote or call left where a macro put code into an `Inlined` tree
    /// without a call (dotty's `enclosingInlineds.last` in `Inliner.expandMacro`).
    pub fn escaped_expansion(&self) -> Option<EscapedExpansion> {
        let outermost = self.enclosing.first().filter(|c| c.escaped)?;
        let file = outermost.file.filter(|_| outermost.span.is_in_other_source());
        Some(EscapedExpansion { span: outermost.span, file })
    }
}
