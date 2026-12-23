// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//! The value class results of structural members, boxed as reflection returns them unboxed
//! (dotty's `maybeBoxingCast`).

use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::{name_kinds, nme};
use syntax::ast::modifiers::Modifiers;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Erased, SymbolId, TypeId, defn};

/// The value class of a structural member's result, with its type and the underlying value's.
struct ValueClass {
    class: SymbolId,
    value: TypeId,
    underlying: TypeId,
}

impl Typer<'_> {
    /// `new V(call.$asInstanceOf$[U])` for value class type `tpe`, `V`, of underlying type `U`.
    pub fn structural_box(&mut self, call: TNodeId, tpe: TypeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
        let v = self.structural_value_class(tpe)?;
        let unboxed = self.cast_to_captured(call, v.underlying)?;
        let span = self.tpd.span(call);
        let arg = self.spliced(unboxed);
        let apply = self.new_value_class(&v, arg, span);
        Ok(self.typed(apply, Pt::Any, ctx))
    }

    /// `{ val x$1 = call; if x$1.isInstanceOf[V] then x$1.asInstanceOf[V] else new V(x$1.asInstanceOf[U]) }`
    /// for value class type `tpe`, `V` (tested with wildcard type arguments), of underlying type
    /// `U`: reflection returns a member
    /// declared of type `V` unboxed, one of a type parameter instantiated to `V` boxed. Refuses
    /// a `V` whose underlying value may be a boxed `V` (`class V(val a: Any) extends AnyVal`).
    pub fn structural_box_unless_boxed(
        &mut self,
        call: TNodeId,
        tpe: TypeId,
        ctx: Ctx,
    ) -> Result<TNodeId, Refusal> {
        let v = self.structural_value_class(tpe)?;
        if self.may_hold_its_box(&v) {
            return Err(Refusal::gap(
                "a structural member through reflectiveSelectable of a value class whose underlying \
                 value may be one",
            ));
        }
        let span = self.tpd.span(call);
        let at = span.start_pos().to_synthetic();
        let name = TName { name: self.fresh_name(span, "x", name_kinds::UNIQUE), is_type: false };
        let any = self.type_tree(tasty::ANY, at, false);
        let tpt = self.spliced(any);
        let rhs = Some(self.spliced(call));
        let mods = self.ast.mods(Modifiers::default());
        let def = self.ast_at(Tree::ValDef { name, tpt, rhs, mods }, at);
        let value = v.value;
        let tested = match self.u.applied(value).map(|(tycon, args)| (tycon, args.len())) {
            Some((tycon, arity)) => {
                let wild = self.u.intern_type(tasty::Type::Bounds(tasty::NOTHING, tasty::ANY));
                let wildcards = self.u.intern_types(&vec![wild; arity]);
                self.u.intern_type(tasty::Type::Applied(tycon, wildcards))
            }
            None => value,
        };
        let cond = self.ast_type_op(name, nme::IS_INSTANCE_OF, tested, at);
        let thenp = self.ast_type_op(name, nme::AS_INSTANCE_OF, value, at);
        let unboxed = self.ast_type_op(name, nme::AS_INSTANCE_OF, v.underlying, at);
        let elsep = Some(self.new_value_class(&v, unboxed, span));
        let test = self.ast_at(Tree::If { cond, thenp, elsep, inline: false }, span);
        let stats = self.ast.list(&[def]);
        let block = self.ast_at(Tree::Block { stats, expr: Some(test) }, span);
        Ok(self.typed(block, Pt::Type(value), ctx))
    }

    /// The value class of type `tpe`, widened, its by-name result if it is one.
    fn structural_value_class(&mut self, tpe: TypeId) -> Result<ValueClass, Refusal> {
        let widened = self.u.widen(tpe);
        let value = self.u.by_name(widened).unwrap_or(widened);
        let value = self.u.dealias(value);
        let class = self
            .u
            .value_class(value)
            .ok_or(Refusal::gap("structural member of an intersected value class"))?;
        let field =
            self.u.underlying(class).ok_or(Refusal::gap("value class without an underlying value"))?;
        let underlying = self.u.member_info(value, field);
        let underlying = self.final_result(underlying);
        Ok(ValueClass { class, value, underlying })
    }

    /// Whether a boxed `v` may be a value of its underlying type: that type erases to `Object`
    /// or to a class `v` derives from.
    fn may_hold_its_box(&mut self, v: &ValueClass) -> bool {
        let Erased::Class(name) = self.u.erase(v.underlying) else { return false };
        if name == defn::OBJECT {
            return true;
        }
        self.resolve_full_name(&name, true).is_none_or(|c| self.u.derives_from(v.class, c))
    }

    /// `new V[Ts](arg)` of value class `v` at `span`.
    fn new_value_class(&mut self, v: &ValueClass, arg: NodeId, span: Span) -> NodeId {
        let start = span.start_pos().to_synthetic();
        let class_ref = crate::defn::type_ref(self.u, v.class);
        let tpt = self.type_tree(class_ref, start, false);
        let new = self.tpd.node(T::New { tpt }, start, Some(class_ref), None);
        let new = self.spliced(new);
        let init = TName { name: self.name(nme::CONSTRUCTOR), is_type: false };
        let mut fun = self.ast_at(Tree::Select { qualifier: new, name: init }, start);
        if let Some(targs) = self.u.applied(v.value).map(|(_, targs)| targs.to_vec()) {
            let targs: Vec<NodeId> = targs
                .into_iter()
                .map(|a| {
                    let tree = self.type_tree(a, start, false);
                    self.spliced(tree)
                })
                .collect();
            let args = self.ast.list(&targs);
            fun = self.ast_at(Tree::TypeApply { fun, args }, start);
        }
        let args = self.ast.list(&[arg]);
        self.ast_at(Tree::Apply { fun, args }, span)
    }

    /// `x.op[tpe]` of local value `x` at `at`.
    fn ast_type_op(&mut self, x: TName, op: &str, tpe: TypeId, at: Span) -> NodeId {
        let qualifier = self.ast_at(Tree::Ident { name: x }, at);
        let name = TName { name: self.name(op), is_type: false };
        let fun = self.ast_at(Tree::Select { qualifier, name }, at);
        let targ = self.type_tree(tpe, at, false);
        let targ = self.spliced(targ);
        let args = self.ast.list(&[targ]);
        self.ast_at(Tree::TypeApply { fun, args }, at)
    }

    /// Node `tree` at `span`.
    fn ast_at(&mut self, tree: Tree, span: Span) -> NodeId {
        let node = self.ast.node(tree);
        self.ast.with_span(node, span);
        node
    }
}
