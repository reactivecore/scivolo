// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//! The definitions of inline accessors that take the accessed member's receiver as their first
//! parameter (dotty's `MakeInlineablePassing`, `accessorDef` with `passReceiverAsArg`).

use super::super::Typer;
use super::Access;
use super::accessor_spans::accessor_span;
use super::accessor_types::Clause;
use super::forwarding::{accessor_params, applied_to_params, assigned_param, method_clauses};
use super::passing::Receiver;
use crate::tpd::{TNodeId, Tree as T};
use names::name_kinds;
use syntax::ast::flags as f;
use syntax::ast::modifiers::Modifiers;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{NameId, SymbolId, Type, TypeId, Universe};

/// The name the receiver parameter has until the accessor is typed, renamed to `x$0` then, the
/// name a setter's value parameter has too.
const RECEIVER: &str = "x$0$receiver";

/// The refusal of an accessor whose types it cannot state by its own type parameters.
const LOCAL_TYPES: &str = "inline accessor of a type built of the inline method's types";

/// What a receiver passing accessor forwards to.
pub struct Passing {
    /// The member its body selects from the receiver.
    accessed: SymbolId,
    /// The names of its type parameters, which are distinct only until it is typed.
    pub type_params: Vec<NameId>,
    span: Span,
}

/// Makes `def name[Ls, Ts](x$0: R)(ps): T = x$0.m[Ts](ps)` in class `host` for `access` of member
/// `m` with type parameters `Ts` and receivers of type `R` over the inline method's types `Ls`, or
/// `def name[Ls](x$0: R)(x$0: T): Unit = x$0.m = x$0` for a setter; `None`, reported at `span`,
/// for a receiver whose type selects from the inline method's types or is of a class in it.
pub fn passing_def(
    t: &mut Typer<'_>,
    host: SymbolId,
    name: &str,
    access: Access,
    receiver: &Receiver,
    span: Span,
) -> Option<(NodeId, Passing)> {
    let accessed = access.member;
    t.complete(accessed);
    let info = t.u.member_info(receiver.tpe, accessed);
    let mut info = dealiased(t.u, info);
    let symbols = t.syms.param_clauses.get(&accessed).cloned().unwrap_or_default();
    let mut clauses = vec![local_clause(t, receiver, span)?];
    if !access.setter {
        clauses.extend(method_clauses(t.u, &mut info, symbols));
    }
    let type_params = distinct_type_params(t.u, &mut clauses);
    let info = t.u.by_name(info).unwrap_or(info);

    let at = accessor_span(t, host, accessed, span);
    let own_name = TName { name: t.name(RECEIVER), is_type: false };
    let qualifier = t.ast.node(Tree::Ident { name: own_name });
    let member = TName { name: t.name(&t.u.symbol(accessed).name.clone()), is_type: false };
    let mut rhs = t.ast.node(Tree::Select { qualifier, name: member });
    t.accessors.receiver_selects.insert(rhs);
    let result = if access.setter {
        let params = vec![(t.u.intern_name(&name_kinds::synthetic_param(0)), info)];
        clauses.push(Clause { binder: None, params, syms: Vec::new(), flags: f::TERM_PARAM });
        crate::defn::type_ref(t.u, t.defn.unit)
    } else {
        info
    };

    let leading = leading_type_clauses(&clauses);
    let mut type_defs = Vec::new();
    for i in 0..leading {
        type_defs.extend(accessor_params(t, &clauses[..=i]));
    }
    let tpt = t.accessor_tpt(receiver.tpe, &clauses[..1]);
    let mods = t.ast.mods(Modifiers::with_flags(f::TERM_PARAM));
    let receiver_def = t.ast.node(Tree::ValDef { name: own_name, tpt, rhs: None, mods });
    let mut defs = if type_defs.is_empty() { Vec::new() } else { vec![t.ast.list(&type_defs)] };
    defs.push(t.ast.list(&[receiver_def]));
    for i in 1..clauses.len() {
        if i >= leading {
            let params = accessor_params(t, &clauses[..=i]);
            defs.push(t.ast.list(&params));
        }
        rhs = match access.setter {
            true => assigned_param(t, rhs, &clauses[i]),
            false => applied_to_params(t, rhs, &clauses[i], at),
        };
    }

    let tpt = t.accessor_tpt(result, &clauses);
    let paramss = t.ast.clauses(&defs);
    let private = t.u.symbol(accessed).flags.has(tasty::tags::PRIVATE);
    let flags = f::SYNTHETIC.or(if private { f::FINAL } else { f::EMPTY });
    let mods = t.ast.mods(Modifiers::with_flags(flags));
    let name = TName { name: t.name(name), is_type: false };
    let def = t.ast.node(Tree::DefDef { name, paramss, tpt, rhs: Some(rhs), mods });
    t.ast.with_span(def, at);
    Some((def, Passing { accessed, type_params, span }))
}

/// The type parameters that stand for the types of the inline method `receiver` refers to;
/// `None`, reported at `span`, if one is a class or selected from a prefix.
fn local_clause(t: &mut Typer<'_>, receiver: &Receiver, span: Span) -> Option<Clause> {
    let locals = &receiver.locals;
    let selected = t.u.any_part(receiver.tpe, &mut |u, p| {
        u.sym_of(p).is_some_and(|s| locals.contains(&s)) && !matches!(u.ty(p), Type::Sym(None, _))
    });
    let mut params = Vec::new();
    for &l in locals {
        let bounds = t.u.info(l);
        if selected || !matches!(t.u.ty(bounds), Type::Bounds(..)) {
            t.unsupported_at(span, LOCAL_TYPES);
            return None;
        }
        let name = t.u.symbol(l).name.clone();
        params.push((t.u.intern_name(&name), bounds));
    }
    Some(Clause { binder: None, params, syms: locals.clone(), flags: f::TYPE_PARAM })
}

/// How many of `clauses` come before the receiver: the inline method's types and the type
/// parameters the accessed member starts with (dotty's `addQualType`).
fn leading_type_clauses(clauses: &[Clause]) -> usize {
    clauses.iter().take(2).take_while(|c| c.flags.is(f::TYPE_PARAM)).count()
}

/// Gives the type parameters of `clauses` before the receiver distinct names, as `A` of the
/// inline method in `def show[A](b: Box[A]) = b.pair[Int](1)` and of `def pair[A]`; the names
/// they had.
fn distinct_type_params(u: &mut Universe, clauses: &mut [Clause]) -> Vec<NameId> {
    let leading = leading_type_clauses(clauses);
    let mut names: Vec<NameId> = Vec::new();
    for clause in &mut clauses[..leading] {
        for (name, _) in &mut clause.params {
            let own = *name;
            if names.contains(&own) {
                let distinct = format!("{}$type{}", u.name(own), names.len());
                *name = u.intern_name(&distinct);
            }
            names.push(own);
        }
    }
    names
}

impl Passing {
    /// Gives the type parameters and the receiver of typed accessor `def`, and the reference to
    /// the receiver, the names dotty gives them; refuses a body that selects another member than
    /// the one accessed, as an overload of it.
    pub fn finish(&self, t: &mut Typer<'_>, def: TNodeId) {
        let T::DefDef { paramss, rhs: Some(rhs), .. } = *t.tpd.tree(def) else { return };
        let inner = t.tpd.subtrees(rhs);
        if !inner.iter().any(|&n| t.tpd.sym(n) == Some(self.accessed)) {
            return t.unsupported_at(self.span, "inline accessor of an overloaded method");
        }

        let clauses = t.tpd.clause_items(paramss).to_vec();
        let params: Vec<TNodeId> = clauses.iter().flat_map(|&c| t.tpd.items(c).to_vec()).collect();
        let is_type = |t: &Typer<'_>, p: TNodeId| matches!(t.tpd.tree(p), T::TypeDef { .. });
        let type_defs: Vec<TNodeId> = params.iter().copied().take_while(|&p| is_type(t, p)).collect();
        for (&p, &name) in type_defs.iter().zip(&self.type_params) {
            let name = t.u.name(name).to_owned();
            rename(t, p, &name);
        }
        let Some(&receiver) = params.get(type_defs.len()) else { return };
        let x0 = name_kinds::synthetic_param(0);
        rename(t, receiver, &x0);
        let sym = t.tpd.sym(receiver);
        let name = TName { name: t.name(&x0), is_type: false };
        for n in inner {
            if matches!(t.tpd.tree(n), T::Ident { .. }) && t.tpd.sym(n) == sym {
                t.tpd.get_mut(n).tree = T::Ident { name };
            }
        }
    }
}

/// Renames parameter definition `def` and its symbol to `to`.
fn rename(t: &mut Typer<'_>, def: TNodeId, to: &str) {
    let new = t.name(to);
    if let T::ValDef { name, .. } | T::TypeDef { name, .. } = &mut t.tpd.get_mut(def).tree {
        name.name = new;
    }
    if let Some(sym) = t.tpd.sym(def) {
        t.u.rename(sym, to);
    }
}

/// Type `t` with its aliases expanded, part by part.
pub fn dealiased(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, p| {
        let d = u.dealias(p);
        (d != p).then(|| dealiased(u, d))
    })
}
