// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Assignments (dotty's `typedAssign`): to variables, through `update` and setters, dynamic.

use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// `q.x_=` for typed assignment target `lhs`, `q.x` of tree `lhs_tree` with its implicit
    /// arguments, if `q` has a member `x_=`; `x_=` for a member `x` of an enclosing class, not a
    /// Java field (the setter case of dotty's `typedAssign`).
    /// For an identifier, also the class whose setter it must name.
    fn setter_select(&mut self, lhs: TNodeId, lhs_tree: NodeId) -> Option<(NodeId, Option<SymbolId>)> {
        if self.is_error(lhs) {
            return None;
        }
        let mut core = lhs;
        while let T::Apply { fun, .. } = *self.tpd.tree(core)
            && matches!(self.ast.tree(lhs_tree), Tree::Select { .. })
        {
            core = fun;
        }
        let (select, owner) = match *self.tpd.tree(core) {
            T::Select { qualifier, name } => {
                let setter = format!("{}_=", self.text(name.name));
                let pre = self.tpd.tpe(qualifier);
                self.members_found(pre, &setter, false)?;
                let name = TName { name: self.name(&setter), is_type: false };
                let qualifier = self.spliced(qualifier);
                (self.ast.node(Tree::Select { qualifier, name }), None)
            }
            T::Ident { name } => {
                let sym = self.tpd.sym(core).filter(|&s| !self.is_java_member(s))?;
                let owner = self.u.symbol(sym).owner?;
                let setter = format!("{}_=", self.text(name.name));
                if let Some((Some(pre), _)) = self.u.sym_ref(self.tpd.tpe(core))
                    && self.u.this_of(pre).is_none()
                {
                    let [s] = self.members_found(pre, &setter, false)?.syms[..] else { return None };
                    let tpe = self.ref_type(Some(pre), s);
                    let name = TName { name: self.name(&setter), is_type: false };
                    let ident = self.tpd.node(T::Ident { name }, self.ast.span(lhs_tree), Some(tpe), Some(s));
                    return Some((self.spliced(ident), None));
                }
                let has_setter = self.u.is_class(owner) && !self.u.decl(owner, &setter).ok()?.is_empty();
                has_setter.then_some(())?;
                let name = TName { name: self.name(&setter), is_type: false };
                (self.ast.node(Tree::Ident { name }), Some(owner))
            }
            _ => return None,
        };
        self.ast.with_span(select, self.ast.span(lhs_tree));
        Some((select, owner))
    }

    /// The owner of the method typed call `call` calls.
    pub fn called_owner(&self, call: TNodeId) -> Option<SymbolId> {
        self.u.symbol(self.tpd.sym(self.tpd.meth_part(call))?).owner
    }

    /// `x = v` for a variable `x`, a `var` parameter of a library class but, on Native, of one standing
    /// for a Java class among them, or a dynamic `updateDynamic` call typed for `pt` (dotty's
    /// `typedAssign`); `q.x = v` with a setter `x_=`, structural or a member, becomes `q.x_=(v)`.
    pub fn typed_assign(&mut self, id: NodeId, (lhs, rhs): (NodeId, NodeId), pt: Pt, ctx: Ctx) -> TNodeId {
        if let Tree::Apply { fun, args } = *self.ast.tree(lhs) {
            let name = TName { name: self.name(names::nme::UPDATE), is_type: false };
            let select = self.ast.node(Tree::Select { qualifier: fun, name });
            let fun_span = self.ast.span(fun);
            self.ast.with_span(select, Span::synthetic(fun_span.start(), fun_span.end()));
            let mut items = self.ast.items(args).to_vec();
            items.push(rhs);
            let args = self.ast.list(&items);
            let update = self.ast.node(Tree::Apply { fun: select, args });
            let span = Span::synthetic(self.ast.span(lhs).start(), self.ast.written_span(rhs).end());
            self.ast.with_span(update, span);
            return self.typed_apply(update, select, args, Pt::Any, ctx);
        }
        let lhs_tree = lhs;
        let outer = self.dynamic.lhs.replace(lhs);
        let lhs = self.typed(lhs, Pt::Any, ctx.with_mode(ctx.mode.with(Mode::ASSIGNMENT_LHS)));
        self.dynamic.lhs = outer;
        let structural = self.dynamic.lhs_qual.take();
        if self.is_pending_dynamic(lhs) {
            return self.typed_dynamic_assign(lhs, rhs, pt, ctx);
        }
        let var = self.tpd.sym(lhs).filter(|&s| {
            let kind = self.u.symbol(s).kind;
            let kind =
                kind == Kind::Val || kind == Kind::Param && (self.u.targets_jvm() || !self.is_java_member(s));
            kind && self.u.symbol(s).flags.has(tasty::tags::MUTABLE)
        });
        let Some(var) = var else {
            if let Some(call) = self.extension_setter_call(id, (lhs, lhs_tree), rhs, ctx) {
                return call;
            }
            if let Some(select) = self.refined_setter(lhs, lhs_tree, structural) {
                let args = self.ast.list(&[rhs]);
                let call = self.ast.node(Tree::Apply { fun: select, args });
                self.ast.with_span(call, self.ast.span(id));
                return self.typed_apply(call, select, args, Pt::Any, ctx);
            }
            if let Some((setter, owner)) = self.setter_select(lhs, lhs_tree) {
                let args = self.ast.list(&[rhs]);
                let call = self.ast.node(Tree::Apply { fun: setter, args });
                let span = Span::synthetic(self.ast.span(lhs_tree).start(), self.ast.span(rhs).end());
                self.ast.with_span(call, span);
                let typed = self.typed_apply(call, setter, args, Pt::Any, ctx);
                if owner.is_some_and(|o| self.called_owner(typed) != Some(o)) {
                    return self.unsupported(id, "setter of a member shadowed by another `_=`");
                }
                return typed;
            }
            return self.reassignment_to_val(id, (lhs, lhs_tree), rhs, (pt, ctx));
        };
        self.complete(var);
        self.note_assignment(var, lhs);
        let info = match self.tpd.get(lhs).tpe {
            Some(t) if matches!(self.u.ty(t), Type::Sym(Some(_), _)) => self.u.widen(t),
            _ => self.u.info(var),
        };
        let info = self.approximate_wildcard_selections(info, var, -1);
        let rhs = self.typed(rhs, Pt::Type(info), ctx);
        let unit = self.unit_type();
        let span = self.ast.span(id);
        self.tpd.node(T::Assign { lhs, rhs }, span, Some(unit), None)
    }

    /// `t`, the type of variable `var` as seen from the prefix of an assignment's left side, at
    /// variance `v`, with each type parameter of a class enclosing `var` or a base class of one
    /// selected on an unstable prefix that gives it a wildcard argument replaced by the argument's
    /// bound on that side; an invariant type argument mentioning one makes the applied type
    /// `Nothing` below, `Any` above. At variance -1 this is the type a value assigned to `var` must
    /// have, as `L` for `box.v` of `var box: Box[? >: L]` (dotty's `lhsBounds` in `typedAssign`);
    /// a selection the declared type of `var` holds, as `Box[?]#T` of `var w = any.v`, stays.
    fn approximate_wildcard_selections(&mut self, t: TypeId, var: SymbolId, v: i8) -> TypeId {
        let ty = *self.u.ty(t);
        match ty {
            Type::Sym(Some(prefix), p)
                if !self.u.is_value_path(prefix) && self.seen_param(var, p) && !self.declares(var, t) =>
            {
                let Some(arg) = self.u.arg_for_param(prefix, p) else { return t };
                self.u.bounds(arg).map_or(t, |(lo, hi)| if v < 0 { lo } else { hi })
            }
            Type::Applied(tycon, args) => {
                let Some(c) = self.u.class_symbol(tycon) else { return t };
                let variances = self.u.variances(c);
                let mut mapped = Vec::new();
                for (i, a) in self.u.types_of(args).to_vec().into_iter().enumerate() {
                    let variance = self.u.arg_variance(a, variances.get(i).copied().unwrap_or(0), v);
                    let x = self.approximate_wildcard_selections(a, var, variance);
                    if variance == 0 && self.approximate_wildcard_selections(a, var, 1) != a {
                        return if v < 0 { tasty::NOTHING } else { tasty::ANY };
                    }
                    mapped.push(x);
                }
                self.u.intern_applied(tycon, &mapped)
            }
            Type::And(a, b) => {
                let x = self.approximate_wildcard_selections(a, var, v);
                let y = self.approximate_wildcard_selections(b, var, v);
                self.u.intern_type(Type::And(x, y))
            }
            Type::Or(a, b, soft) => {
                let x = self.approximate_wildcard_selections(a, var, v);
                let y = self.approximate_wildcard_selections(b, var, v);
                self.u.intern_type(Type::Or(x, y, soft))
            }
            Type::Bounds(lo, hi) => {
                let x = self.approximate_wildcard_selections(lo, var, -v);
                let y = self.approximate_wildcard_selections(hi, var, v);
                self.u.intern_type(Type::Bounds(x, y))
            }
            _ => t,
        }
    }

    /// Whether type parameter `p` belongs to the class of member variable `var`, a class enclosing
    /// it or a base class of one, so that seeing `var`'s type from a prefix can select it there.
    fn seen_param(&mut self, var: SymbolId, p: SymbolId) -> bool {
        let Some(param_owner) = self.u.symbol(p).owner else { return false };
        let mut owner = self.u.symbol(var).owner.filter(|&o| self.u.is_class(o));
        while let Some(o) = owner {
            if self.u.is_class(o) && self.u.derives_from(o, param_owner) {
                return true;
            }
            owner = self.u.symbol(o).owner;
        }
        false
    }

    /// Whether the declared type of `var` has `t` as a part.
    fn declares(&mut self, var: SymbolId, t: TypeId) -> bool {
        let info = self.u.info(var);
        self.u.any_part(info, &mut |_, part| part == t)
    }
}
