// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Trees.scala
//! The overloaded calls macros build (dotty's `applyOverloaded`).

use super::{AMBIGUOUS, NO_APPLICABLE, NO_SIZE, Resolution, Unchosen};
use crate::ctx::{Ctx, Mode};
use crate::inlining::{CallArg, OverloadedCall};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::protos::FunProto;
use crate::typer::{Pt, Refusal, Typer};
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{SymbolId, Type};

impl Typer<'_> {
    /// Chooses the method that `call`, which a macro builds by `Select.overloaded`, is of, as the
    /// typer chooses one for a written call, but without implicit conversions of the arguments and
    /// without making them one tuple: among the methods with as many type parameters as `call`
    /// has type arguments and no implicit clause second, and by the result type it expects. Given
    /// the span of the expansion and the context of its inline call, if it is in one. `None` if
    /// none or several apply, for which dotty's assertion fails; refused where the typer refuses
    /// a written call (dotty's `applyOverloaded`).
    pub fn chosen_for_macro(
        &mut self,
        call: &OverloadedCall,
        (at, ctx): (Span, Option<Ctx>),
    ) -> Result<Option<SymbolId>, Refusal> {
        let ctx = ctx.unwrap_or_else(|| Ctx::root(self));
        let ctx = ctx.with_mode(ctx.mode.with(Mode::NO_VIEWS));
        let mut alternatives = Vec::new();
        for &m in &call.members {
            self.complete(m);
            if self.is_macro_alternative(call, m) {
                alternatives.push(m);
            }
        }

        let (args, typed) = call.args.iter().map(|a| self.typed_call_arg(a, at)).unzip();
        let proto = self.protos.len();
        self.protos.push(FunProto {
            args,
            ctx,
            typed: Some(typed),
            pt: call.to.map_or(Pt::Any, Pt::Type),
            member: None,
            deep: call.to.is_some(),
            dual: None,
            using: false,
        });
        let pt = Pt::Fun(proto);
        let resolution = Resolution { prefix: Some(call.qual), pt, ctx, member: None, tupling: false };

        let reported = self.diags.items.len();
        let chosen = match alternatives[..] {
            [] => Err(NO_APPLICABLE.into()),
            _ => resolution.choose(self, &alternatives),
        };
        self.retract_diags(reported);
        match chosen {
            Ok(m) => Ok(Some(m)),
            Err(Unchosen { what: NO_APPLICABLE | NO_SIZE | AMBIGUOUS, .. }) => Ok(None),
            Err(Unchosen { what, .. }) => Err(what),
        }
    }

    /// Tells whether `m` takes as many type arguments as `call` has and has no implicit clause
    /// second.
    fn is_macro_alternative(&mut self, call: &OverloadedCall, m: SymbolId) -> bool {
        let tpe = self.u.intern_type(Type::Sym(Some(call.qual), m));
        let info = self.method_info(tpe).unwrap_or(tpe);
        let targs = self.u.poly(info).map_or(0, |p| p.params.len());
        let implicit_second = targs == 0
            && self.u.method(info).is_some_and(|m| {
                let result = m.result;
                self.u.method(result).is_some_and(|next| next.implicit)
            });
        targs == call.targs && !implicit_second
    }

    /// Makes the untyped and the typed tree that stand for argument `arg` at `at`.
    fn typed_call_arg(&mut self, arg: &CallArg, at: Span) -> (NodeId, Option<TNodeId>) {
        let typed = self.tpd.node(T::TypeTree { inferred: true }, at, Some(arg.tpe), None);
        let splice = self.ast.node(Tree::TypeTree);
        self.ast.with_span(splice, at);
        self.splices.insert(splice, typed);
        let Some(name) = &arg.name else { return (splice, Some(typed)) };
        let name = TName { name: self.names.intern(name), is_type: false };
        let named = self.ast.node(Tree::NamedArg { name, arg: splice });
        self.ast.with_span(named, at);
        (named, Some(typed))
    }
}
