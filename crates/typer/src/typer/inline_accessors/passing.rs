// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//! References through inline accessors that take the accessed member's receiver as their first
//! parameter (dotty's `MakeInlineablePassing`, `useSetter`).

use super::super::Typer;
use super::accessor_defs::accessor_host;
use super::passing_defs::{Passing, dealiased, passing_def};
use super::{Access, MakeInlineable, Pending};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::name_kinds;
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The receiver a passing accessor takes: its type, aliases expanded, and the types defined in
/// the inline method that it refers to, which become the accessor's type parameters.
pub struct Receiver {
    /// The widened type of the selection's qualifier, aliases expanded.
    pub tpe: TypeId,
    /// The types defined in the inline method that `tpe` refers to.
    pub locals: Vec<SymbolId>,
}

impl MakeInlineable {
    /// Replaces selection `s` of `sym`, applied to its type arguments if it has type parameters,
    /// by a call of an accessor in the method's class that takes the selection's qualifier, if no
    /// class around the method can host an accessor of `sym`: `c.x` becomes `inline$x$i1(c)`,
    /// `c.m[Int]` becomes `inline$m$i1[Int](c)`; whether it did (dotty's `MakeInlineablePassing`).
    pub fn pass_receiver(&self, t: &mut Typer<'_>, s: TNodeId, sym: SymbolId) -> bool {
        let (select, targs) = match *t.tpd.tree(s) {
            T::TypeApply { fun, args } => (fun, t.tpd.items(args).to_vec()),
            _ => (s, Vec::new()),
        };
        let T::Select { qualifier, .. } = *t.tpd.tree(select) else { return false };
        if t.u.is_constructor(sym) || accessor_host(t.u, sym, self.ctx.owner).is_some() {
            return false;
        }
        let Some(host) = passing_host(t.u, self.meth) else { return false };
        let span = t.tpd.span(select);
        let receiver = self.receiver(t, qualifier);
        let name = t.u.symbol(sym).name.clone();
        let unique = t.fresh_name(span, &name, name_kinds::UNIQUE_INLINE);
        let suffix = t.names.text(unique)[name.len()..].to_owned();
        let getter = name_kinds::inline_accessor(&format!("{name}{suffix}"));
        let access = Access { member: sym, setter: false };
        let Some(getter) = self.passing_accessor(t, host, &getter, access, &receiver, span) else {
            return false;
        };
        t.defined_accessor((unique, &name), getter, span);
        let at = Span::at(span.start());
        let Some((fun, info)) = passing_fun(t, getter, &receiver.locals, &targs, at) else {
            t.unsupported_at(span, "inline accessor outside the bounds of its type parameters");
            return false;
        };

        let Some(result) = t.u.method(info).map(|m| m.result) else { return false };
        let method = t.u.method(result).is_some();
        let end = targs.iter().fold(t.tpd.span(qualifier).end(), |end, &a| end.max(t.tpd.span(a).end()));
        let args = t.tpd.list(&[qualifier]);
        let node = t.tpd.get_mut(s);
        (node.tree, node.tpe, node.sym) = (T::Apply { fun, args }, Some(result), None);
        if method {
            node.span = Span::synthetic(span.start(), end);
        }
        true
    }

    /// Replaces assignment `a` to `var` through the passing getter `pass_receiver` made of its
    /// left-hand side by a call of the setter of that name: `inline$x$i1(c) = e` becomes
    /// `inline$x_=$i1(c)(e)` (dotty's `useSetter`).
    pub fn pass_setter(&self, t: &mut Typer<'_>, a: TNodeId, var: SymbolId) {
        let T::Assign { lhs, rhs } = *t.tpd.tree(a) else { return };
        let T::Apply { fun, args } = *t.tpd.tree(lhs) else { return };
        let (Some(getter), Some(host)) = (t.tpd.sym(t.tpd.meth_part(fun)), passing_host(t.u, self.meth))
        else {
            return;
        };
        let qualifier = t.tpd.items(args)[0];
        let receiver = self.receiver(t, qualifier);
        let prefix = name_kinds::inline_accessor(&t.u.symbol(var).name);
        let setter = format!("{prefix}_={}", &t.u.symbol(getter).name[prefix.len()..]);
        let span = t.tpd.span(lhs);
        let access = Access { member: var, setter: true };
        let Some(setter) = self.passing_accessor(t, host, &setter, access, &receiver, span) else { return };
        let accessed = t.u.symbol(var).name.clone();
        let unique = t.u.symbol(getter).name[name_kinds::inline_accessor("").len()..].to_owned();
        let unique = t.name(&unique);
        t.defined_accessor((unique, &accessed), setter, span);
        let Some((fun, info)) = passing_fun(t, setter, &receiver.locals, &[], Span::at(span.start())) else {
            return;
        };

        let Some(result) = t.u.method(info).map(|m| m.result) else { return };
        let node = t.tpd.get_mut(lhs);
        (node.tree, node.tpe) = (T::Apply { fun, args }, Some(result));
        let args = t.tpd.list(&[rhs]);
        t.tpd.get_mut(a).tree = T::Apply { fun: lhs, args };
    }

    /// The receiver of a passing accessor for `qualifier`.
    fn receiver(&self, t: &mut Typer<'_>, qualifier: TNodeId) -> Receiver {
        let widened = t.u.widen(t.tpd.tpe(qualifier));
        let tpe = dealiased(t.u, widened);
        Receiver { tpe, locals: local_refs(t.u, tpe, self.meth) }
    }

    /// The passing accessor `name` of `access` for `receiver`, entered in class `host` for a
    /// reference at `span`.
    fn passing_accessor(
        &self,
        t: &mut Typer<'_>,
        host: SymbolId,
        name: &str,
        access: Access,
        receiver: &Receiver,
        span: Span,
    ) -> Option<SymbolId> {
        if t.accessors.closed.contains(&host) {
            t.unsupported_at(span, "inline accessor in a class whose body is typed already");
            return None;
        }
        let (def, passing) = passing_def(t, host, name, access, receiver, span)?;
        let actx = Ctx { owner: host, ..self.ctx };
        t.index(&[def], actx);
        let sym = t.syms.by_tree[&def];
        t.complete(sym);
        let info = t.u.info(sym);
        let info = with_names(t.u, info, &passing);
        t.u.set_info(sym, info);
        t.accessors.pending.entry(host).or_default().push(Pending { def, ctx: actx, passing: Some(passing) });
        Some(sym)
    }
}

/// The class of inline method `meth` that hosts its passing accessors.
fn passing_host(u: &Universe, meth: SymbolId) -> Option<SymbolId> {
    u.symbol(meth).owner.filter(|&c| u.symbol(c).kind == Kind::Class)
}

/// A reference to accessor `target` at `at`, applied to the types `locals` and the type arguments
/// `targs` if any, and its method type.
fn passing_fun(
    t: &mut Typer<'_>,
    target: SymbolId,
    locals: &[SymbolId],
    targs: &[TNodeId],
    at: Span,
) -> Option<(TNodeId, TypeId)> {
    t.complete(target);
    let fun = t.member_ref(target, at);
    if locals.is_empty() && targs.is_empty() {
        return Some((fun, t.u.info(target)));
    }
    let mut types: Vec<TypeId> = locals.iter().map(|&l| crate::defn::type_ref(t.u, l)).collect();
    let mut trees: Vec<TNodeId> = types.iter().map(|&a| t.type_tree(a, at, false)).collect();
    types.extend(targs.iter().map(|&a| t.tpd.tpe(a)));
    trees.extend_from_slice(targs);
    let tpe = t.instantiated(fun, &types).ok()?;
    Some((t.build().type_apply(fun, &trees, tpe, at), tpe))
}

/// Accessor type `info` with its type parameters named as `passing` gives and its receiver
/// parameter named `x$0`.
fn with_names(u: &mut Universe, info: TypeId, passing: &Passing) -> TypeId {
    match *u.ty(info) {
        Type::Poly { binder, params, result } => {
            let mut params = u.params_of(params).to_vec();
            for (p, name) in params.iter_mut().zip(&passing.type_params) {
                p.0 = *name;
            }
            let params = u.intern_params(&params);
            let result = with_names(u, result, passing);
            u.intern_type(Type::Poly { binder, params, result })
        }
        Type::Method { binder, params, result, implicit, contextual } => {
            let mut params = u.params_of(params).to_vec();
            params[0].0 = u.intern_name(&name_kinds::synthetic_param(0));
            u.intern_method(binder, &params, result, implicit, contextual)
        }
        _ => info,
    }
}

/// The types defined in method `meth` that type `t` refers to, in the reverse order of their
/// first occurrence (dotty's `namedPartsWith`).
fn local_refs(u: &Universe, t: TypeId, meth: SymbolId) -> Vec<SymbolId> {
    let mut found = Vec::new();
    u.for_each_part(t, &mut |u, p| {
        if let Some(s) = u.sym_of(p)
            && u.symbol(s).kind.is_type()
            && crate::sealed::is_contained_in(u, s, meth)
            && !found.contains(&s)
        {
            found.push(s);
        }
    });
    found.reverse();
    found
}
