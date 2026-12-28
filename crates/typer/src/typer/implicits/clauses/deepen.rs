// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Constraining the result of a method with implicit arguments by the call it is the qualifier or
//! the function of, before its arguments are searched again (dotty's `deepenProtoTrans` in
//! `implicitArgs`).

use super::super::super::overloads::ArgMatch;
use super::super::super::{Pt, Typer};
use super::super::views::is_plain_arg;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Span};
use tasty::{SymbolId, TypeId};

/// A qualifier being typed for a call of its member, as `sumSemigroup` in
/// `sumSemigroup.append(1)` (dotty's `SelectionProto` of a `FunProto`).
pub struct SelectionProto {
    /// The qualifier's span.
    span: Span,
    /// The member selected.
    name: String,
    /// The arguments of the call, by their index in `Typer::protos`.
    proto: usize,
    /// Whether the result was constrained by the call already.
    deepened: bool,
}

impl Typer<'_> {
    /// Records that `qualifier` is typed for a call `qualifier.name(args)` expected as `pt`;
    /// tells whether it did, for `leave_selection`.
    pub fn enter_selection(&mut self, qualifier: NodeId, name: &str, pt: Pt) -> bool {
        let Pt::Fun(proto) = pt else { return false };
        let span = self.ast.span(qualifier);
        self.selection_protos.push(SelectionProto { span, name: name.to_owned(), proto, deepened: false });
        true
    }

    /// Ends what `enter_selection` began if it `entered`.
    pub fn leave_selection(&mut self, entered: bool) {
        if entered {
            self.selection_protos.pop();
        }
    }

    /// Constrains the type variables of `tpe`, the result of `tree`'s implicit clause, by the only
    /// member called on it that applies to the call's arguments, typed without expected type, as
    /// `Semigroup[?N]` by `append(1)` to `N >: Int`; once per qualifier. Tells whether it did; not
    /// for arguments other than literals, paths and plain calls, or of types not fully defined.
    pub fn deepened_selection(&mut self, tree: TNodeId, tpe: TypeId) -> bool {
        let span = self.tpd.span(tree);
        let same = |s: &SelectionProto| (s.span.start(), s.span.end()) == (span.start(), span.end());
        let Some(i) = self.selection_protos.iter().rposition(same) else { return false };
        if std::mem::replace(&mut self.selection_protos[i].deepened, true) {
            return false;
        }
        let (name, proto) = (self.selection_protos[i].name.clone(), self.selection_protos[i].proto);
        let Some(types) = self.plain_arg_types(proto) else { return false };
        let ctx = self.protos[proto].ctx;
        let applying: Vec<SymbolId> = self
            .type_members(tpe, &name)
            .into_iter()
            .filter(|&s| {
                let (applies, clean, _) = self
                    .speculatively(|t| t.applicable(s, Some(tpe), &types, false, ArgMatch::Compatible, ctx));
                applies == Some(true) && clean
            })
            .collect();
        let [s] = applying[..] else { return false };
        self.applicable_constraining(s, Some(tpe), &types, ctx) == Some(true)
    }

    /// Constrains the type variables of the call `tree(args)` expected as `pt` by its result, as
    /// `T <: String` in `f()` of `def f[T](using c: Ctx, b: Box[T])(): Either[T, c.R]` where an
    /// `Either[String, A]` is expected, the parameters of its implicit clauses approximated by
    /// wildcards. Tells whether it did; not for a result that refers to the parameters of `args`.
    pub fn deepened_call(&mut self, tree: TNodeId, pt: Pt) -> bool {
        let Pt::Fun(proto) = pt else { return false };
        let pt = self.protos[proto].pt;
        if self.protos[proto].using || !matches!(pt, Pt::Type(_)) {
            return false;
        }

        let meth = self.tpd.sym(self.tpd.meth_part(tree));
        let tpe = self.tpd.tpe(tree);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let approx = self.wildcard_result(info, meth);
        let clause = self.u.method(approx).map(|m| (m.binder, m.result));
        let Some((binder, result)) = clause else { return false };
        !self.mentions_params(result, binder, meth) && self.constrain_applied_result(meth, result, pt).is_ok()
    }

    /// The types of the arguments of `proto` typed without expected type, the trees and
    /// diagnostics dropped; `None` unless all are plain and their types fully defined.
    fn plain_arg_types(&mut self, proto: usize) -> Option<Vec<TypeId>> {
        let (args, ctx) = (self.protos[proto].args.clone(), self.protos[proto].ctx);
        if self.protos[proto].typed.is_some() || !args.iter().all(|&a| is_plain_arg(self.ast, a)) {
            return None;
        }
        let (reported, uniques, counters) =
            (self.diags.items.len(), self.syms.uniques.clone(), self.fresh.counters());
        let (types, clean, _) = self.forgetting_definitions(&args, |t| {
            t.speculatively(|t| {
                let mut types = Vec::new();
                for &a in &args {
                    let typed = t.typed(a, Pt::Any, ctx);
                    let tpe = t.zonk(t.tpd.tpe(typed));
                    types.push(t.is_fully_defined(tpe).then_some(tpe)?);
                }
                Some(types)
            })
        });
        let diagnosed = self.diags.items.len() > reported;
        self.retract_diags(reported);
        self.syms.uniques = uniques;
        self.fresh.reset_counters(counters);
        types.filter(|_| clean && !diagnosed)
    }
}
