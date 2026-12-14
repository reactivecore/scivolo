// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Selections over `scala.Dynamic` (dotty's `Dynamic`): `qual.name` typed as a call of
//! `selectDynamic`, `applyDynamic`, `applyDynamicNamed` or `updateDynamic` with the name.

use super::implicits::Goal;
use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::constant::Constant;
use syntax::ast::{List, NodeId, Span, TName, Tree};
use syntax::config::Features;

/// The dynamic and structural selections pending while a unit is typed.
#[derive(Default)]
pub struct Selections {
    /// The pending dynamic calls, by their placeholder trees.
    pub calls: FxHashMap<TNodeId, DynamicCall>,
    /// The selections written in the source that the `qual.selectDynamic` and like selections of
    /// dynamic calls stand for, by the latter.
    pub origins: FxHashMap<NodeId, NodeId>,
    /// The selections of structural methods not rewritten to `applyDynamic` calls yet.
    pub structural: FxHashSet<TNodeId>,
    /// The left-hand side of the assignment being typed.
    pub lhs: Option<NodeId>,
    /// The qualifier of the left-hand side just typed, if that is a structural value.
    pub lhs_qual: Option<TNodeId>,
}

/// A selection over `Dynamic` left for the application or assignment around it (dotty's
/// `TryDynamicCallType`).
pub struct DynamicCall {
    qual: TNodeId,
    name: String,
    span: Span,
    targs: Vec<NodeId>,
    /// The selection written in the source, if the call stands for one.
    origin: Option<NodeId>,
}

/// The marker trait of the classes whose missing members are dynamic calls.
const DYNAMIC: &str = "scala.Dynamic";

fn is_dynamic_method(name: &str) -> bool {
    matches!(name, nme::APPLY_DYNAMIC | nme::SELECT_DYNAMIC | nme::UPDATE_DYNAMIC | nme::APPLY_DYNAMIC_NAMED)
}

impl Typer<'_> {
    /// Selection `id` of term `name`, which `qual` lacks, as a dynamic call if `qual` derives
    /// from `Dynamic` (dotty's `tryDynamic`): a pending call for an application or assignment,
    /// `qual.selectDynamic("name")` otherwise.
    pub fn try_dynamic(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let text = self.text(name.name).to_owned();
        if name.is_type || is_dynamic_method(&text) || !self.derives_dynamic(qual) {
            return None;
        }
        if ctx.mode.is(Mode::PATTERN) {
            return Some(self.unsupported(id, "Dynamic member in a pattern"));
        }
        let call =
            DynamicCall { qual, name: text, span: self.ast.span(id), targs: Vec::new(), origin: Some(id) };
        if matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) || self.dynamic.lhs == Some(id) {
            return Some(self.pending_dynamic(call));
        }
        Some(self.typed_dynamic_select(call, pt, ctx))
    }

    /// `try_dynamic` for member `name` of `qual` that is inaccessible, unless an extension method
    /// or an implicit conversion may supply it.
    pub fn try_dynamic_inaccessible(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let text = self.text(name.name).to_owned();
        match self.supplied_otherwise(qual, &text, ctx) {
            Ok(false) => self.try_dynamic(id, qual, name, pt, ctx),
            _ => None,
        }
    }

    /// `f.apply` as a pending dynamic call when `f`, applied to arguments, derives from `Dynamic`
    /// and is not itself a dynamic call; an error where an extension method or an implicit
    /// conversion may supply `apply` (dotty's `tryExt` before `tryDynamic`).
    pub fn dynamic_apply_insertion(&mut self, f: TNodeId, ctx: Ctx) -> Result<Option<TNodeId>, Refusal> {
        if self.is_dynamic_expansion(f, true) || !self.derives_dynamic(f) {
            return Ok(None);
        }
        if self.supplied_otherwise(f, nme::APPLY, ctx)? {
            return Err(Refusal::gap("apply of a Dynamic value an extension or conversion may supply"));
        }
        let span = self.adapted_span(f);
        let call = DynamicCall { qual: f, name: nme::APPLY.into(), span, targs: Vec::new(), origin: None };
        Ok(Some(self.pending_dynamic(call)))
    }

    /// Whether `f` is a dynamic call, possibly applied to the implicit arguments of the context
    /// functions it results in, the innermost `apply` `synthetic` (dotty's `isDynamicExpansion`).
    fn is_dynamic_expansion(&self, f: TNodeId, synthetic: bool) -> bool {
        let callee = self.tpd.meth_part(f);
        let Some(m) = self.tpd.sym(callee) else { return false };
        let contextual =
            self.u.symbol(m).owner.is_some_and(|c| self.u.full_name(c).starts_with("scala.ContextFunction"));
        match *self.tpd.tree(callee) {
            _ if is_dynamic_method(&self.u.symbol(m).name) => synthetic,
            T::Select { qualifier, .. } if contextual => {
                self.is_dynamic_expansion(qualifier, self.tpd.span(callee).is_synthetic())
            }
            _ => false,
        }
    }

    /// Whether a visible extension method that takes `qual` or an implicit conversion may supply
    /// member `name` of `qual`.
    fn supplied_otherwise(&mut self, qual: TNodeId, name: &str, ctx: Ctx) -> Result<bool, Refusal> {
        if self.extension_visible(name, ctx) && !self.extensions_reject(qual, name, Pt::Any, ctx) {
            return Ok(true);
        }
        let before = self.constraint.attempt();
        let viewed = self.viewed(qual, Goal::Member(name), ctx);
        self.constraint.abandon(before);
        Ok(viewed?.is_some())
    }

    /// Refuses class template `rhs` with `parents` extending `scala.Dynamic` where `ctx` does not
    /// enable `scala.language.dynamics`.
    pub fn check_dynamics_enabled(&mut self, rhs: NodeId, parents: &[tasty::TypeId], ctx: Ctx) {
        let dynamic = parents.iter().any(|&p| self.u.is_class_named(p, crate::defn::DYNAMIC));
        if dynamic && !self.feature_enabled(Features::DYNAMICS, nme::DYNAMICS, ctx) {
            self.unsupported(rhs, "extension of Dynamic without the dynamics feature");
        }
    }

    /// Whether the type of `qual` derives from `scala.Dynamic`.
    pub fn derives_dynamic(&mut self, qual: TNodeId) -> bool {
        let tpe = self.tpd.tpe(qual);
        let tpe = self.zonk(tpe);
        self.type_derives_dynamic(tpe)
    }

    /// Whether type `t`, either side of an intersection, derives from `Dynamic` (dotty's
    /// `derivesFrom`).
    fn type_derives_dynamic(&mut self, t: tasty::TypeId) -> bool {
        let widened = self.u.widen(t);
        match *self.u.ty(widened) {
            tasty::Type::And(a, b) => self.type_derives_dynamic(a) || self.type_derives_dynamic(b),
            _ => self.derives_from_named(t, DYNAMIC),
        }
    }

    /// A placeholder tree of the error type standing for `call`.
    fn pending_dynamic(&mut self, call: DynamicCall) -> TNodeId {
        let name = TName { name: self.name(&call.name), is_type: false };
        let tpe = self.u.intern_type(tasty::Type::Error);
        let tree = self.tpd.node(T::Select { qualifier: call.qual, name }, call.span, Some(tpe), None);
        self.dynamic.calls.insert(tree, call);
        tree
    }

    /// Whether `f` is a pending dynamic call.
    pub fn is_pending_dynamic(&self, f: TNodeId) -> bool {
        self.dynamic.calls.contains_key(&f)
    }

    /// Refuses the pending dynamic calls no application or assignment took, at the smallest, and
    /// the structural methods no application rewrote.
    pub fn check_dynamic_calls(&mut self) {
        let smallest =
            self.dynamic.calls.values().map(|c| c.span).min_by_key(|s| (s.end() - s.start(), s.start()));
        if let Some(span) = smallest {
            self.unsupported_at(span, "Dynamic member applied through another tree");
        }
        self.check_structural_calls();
    }

    /// Pending call `f` applied to type arguments `targs`: still pending under an application,
    /// `qual.selectDynamic[targs]("name")` otherwise.
    pub fn dynamic_type_apply(&mut self, f: TNodeId, targs: Vec<NodeId>, pt: Pt, ctx: Ctx) -> TNodeId {
        let mut call = self.dynamic.calls.remove(&f).expect("pending dynamic call");
        call.targs = targs;
        if matches!(pt, Pt::Fun(_)) {
            self.dynamic.calls.insert(f, call);
            return f;
        }
        self.typed_dynamic_select(call, pt, ctx)
    }

    fn typed_dynamic_select(&mut self, call: DynamicCall, pt: Pt, ctx: Ctx) -> TNodeId {
        let (fun, name) = self.dynamic_fun(&call, nme::SELECT_DYNAMIC);
        let typed = self.typed_dynamic_call(fun, &[name], pt, ctx);
        if call.targs.is_empty() {
            self.tpd.get_mut(typed).span = call.span;
        }
        typed
    }

    /// Application `id` of pending call `f` to the arguments of `proto` (dotty's
    /// `typedDynamicApply`): `qual.applyDynamic("name")(args)`, or with named arguments
    /// `qual.applyDynamicNamed("name")(("x", a), ("", b))`.
    pub fn dynamic_apply(&mut self, id: NodeId, f: TNodeId, proto: usize, pt: Pt, ctx: Ctx) -> TNodeId {
        let call = self.dynamic.calls.remove(&f).expect("pending dynamic call");
        let args = self.protos[proto].args.clone();
        let named = args.iter().any(|&a| matches!(self.ast.tree(a), Tree::NamedArg { .. }));
        if !named {
            let fun = self.core_dynamic(&call, nme::APPLY_DYNAMIC);
            return self.typed_dynamic_call(fun, &args, pt, ctx);
        }
        let mut tuples = Vec::new();
        for a in args {
            let (name, arg) = match *self.ast.tree(a) {
                Tree::NamedArg { name, arg } => (self.text(name.name).to_owned(), arg),
                _ if self.is_sequence_arg(a) => {
                    return self.unsupported(id, "applyDynamicNamed with a vararg argument");
                }
                _ => (String::new(), a),
            };
            let span = self.ast.span(arg);
            let label = self.string_literal(&name, span.start_pos());
            let tuple2 = TName { name: self.name("scala.Tuple2"), is_type: false };
            let fun = self.ast.node(Tree::TypedSplice { sym: tuple2 });
            self.ast.with_span(fun, span.start_pos());
            let elems = self.ast.list(&[label, arg]);
            let tuple = self.ast.node(Tree::Apply { fun, args: elems });
            self.ast.with_span(tuple, span.to_synthetic());
            tuples.push(tuple);
        }
        let fun = self.core_dynamic(&call, nme::APPLY_DYNAMIC_NAMED);
        self.typed_dynamic_call(fun, &tuples, pt, ctx)
    }

    /// Pending call `lhs` assigned `rhs`, typed for `pt` (dotty's `typedDynamicAssign`):
    /// `qual.updateDynamic("name")(rhs)`.
    pub fn typed_dynamic_assign(&mut self, lhs: TNodeId, rhs: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let call = self.dynamic.calls.remove(&lhs).expect("pending dynamic call");
        let fun = self.core_dynamic(&call, nme::UPDATE_DYNAMIC);
        self.typed_dynamic_call(fun, &[rhs], pt, ctx)
    }

    /// `fun(args)` typed for `pt`, spanning both.
    fn typed_dynamic_call(&mut self, fun: NodeId, args: &[NodeId], pt: Pt, ctx: Ctx) -> TNodeId {
        let (apply, args) = self.applied(fun, args);
        self.typed_apply(apply, fun, args, pt, ctx)
    }

    /// The untyped `fun(args)`, spanning both, and its argument list.
    pub fn applied(&mut self, fun: NodeId, args: &[NodeId]) -> (NodeId, List) {
        let span = self.envelope(self.ast.span(fun), args);
        let args = self.ast.list(args);
        let apply = self.ast.node(Tree::Apply { fun, args });
        self.ast.with_span(apply, span);
        (apply, args)
    }

    /// `qual.dyn_name[targs]("name")` for `call` (dotty's `coreDynamic`).
    fn core_dynamic(&mut self, call: &DynamicCall, dyn_name: &str) -> NodeId {
        let (fun, name) = self.dynamic_fun(call, dyn_name);
        self.applied(fun, &[name]).0
    }

    /// `qual.dyn_name[targs]` for `call` and the literal `"name"` it is applied to.
    fn dynamic_fun(&mut self, call: &DynamicCall, dyn_name: &str) -> (NodeId, NodeId) {
        let qualifier = self.spliced(call.qual);
        let name = TName { name: self.name(dyn_name), is_type: false };
        let mut fun = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(fun, call.span);
        if let Some(origin) = call.origin {
            self.dynamic.origins.insert(fun, origin);
        }
        if !call.targs.is_empty() {
            let span = self.envelope(call.span, &call.targs);
            let args = self.ast.list(&call.targs);
            fun = self.ast.node(Tree::TypeApply { fun, args });
            self.ast.with_span(fun, span);
        }
        let end = self.ast.span(fun).end_pos();
        (fun, self.string_literal(&call.name, end))
    }

    /// `first` widened to the spans of `rest`, synthetic (dotty's `envelope`).
    fn envelope(&self, first: Span, rest: &[NodeId]) -> Span {
        rest.iter().fold(first, |span, &t| span.union(self.ast.span(t))).to_synthetic()
    }

    pub fn string_literal(&mut self, s: &str, span: Span) -> NodeId {
        let value = Constant::String(s.encode_utf16().collect());
        let literal = self.ast.node(Tree::Literal { value });
        self.ast.with_span(literal, span);
        literal
    }
}
