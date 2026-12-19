// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/HoistSuperArgs.scala
//! dotty's `HoistSuperArgs`: a superclass constructor argument defining methods or classes or
//! creating instances of classes that are not static becomes a private method `C$superArg$N`, of
//! the constructor's parameters and the values the call defines before it, called in its place:
//! static in a top-level class, else after the class, local or of the enclosing class.

use super::lift_names::fresh;
use super::local_free::is_term;
use super::walk::subtrees;
use crate::definitions::{symbol, type_ref};
use crate::symbols::{has, is_static};
use crate::{Lower, Result, unsupported};
use names::{name_kinds, nme};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::{LAZY, PRIVATE, STATIC, SYNTHETIC};
use tasty::{Flags, Kind, NameId, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The class whose superclass call is hoisted from, its constructor definition, whether it is
/// local, whether it is not top-level, the methods hoisted so far, where a hoisting involves a
/// method the call defines.
struct Hoister {
    class: SymbolId,
    constr: TNodeId,
    local: bool,
    nested: bool,
    defs: Vec<TNodeId>,
    refused: Option<Span>,
}

pub fn transform(l: &mut Lower, root: TNodeId, td: TNodeId, enclosing: &mut Enclosing) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { return Ok(()) };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return Ok(()) };
    let Some(&parent) = l.tpd.items(parents).first() else { return Ok(()) };
    let owner = l.u.symbol(class).owner.expect("a class's owner");
    let (local, nested) = (is_term(l, owner), l.u.symbol(owner).kind != Kind::Package);
    let mut h = Hoister { class, constr, local, nested, defs: Vec::new(), refused: None };
    from_call(l, &mut h, parent, &mut Vec::new());
    for stat in l.tpd.items(body).to_vec() {
        let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(stat) else { continue };
        if !l.tpd.sym(stat).is_some_and(|s| l.u.is_constructor(s)) {
            continue;
        }
        let Tree::Block { stats, .. } = *l.tpd.tree(rhs) else { continue };
        let Some(&self_call) = l.tpd.items(stats).first() else { continue };
        h.constr = stat;
        from_call(l, &mut h, self_call, &mut Vec::new());
    }
    if let Some(span) = h.refused {
        return unsupported(span, "hoisting superclass constructor arguments with methods the call defines");
    }
    if h.defs.is_empty() {
        return Ok(());
    }
    if !nested {
        let stats: Vec<TNodeId> = l.tpd.items(body).iter().copied().chain(h.defs).collect();
        let body = l.tpd.list(&stats);
        l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
        return Ok(());
    }
    let Some(t) = enclosing.of(l, root, td) else { return Ok(()) };
    let mut items = l.tpd.items(stats_of(l, t).expect("statements")).to_vec();
    let i = items.iter().position(|&s| s == td).expect("the class definition");
    items.splice(i + 1..i + 1, h.defs);
    let stats = l.tpd.list(&items);
    match l.tpd.tree(t).clone() {
        Tree::Block { expr, .. } => l.tpd.get_mut(t).tree = Tree::Block { stats, expr },
        Tree::Template { constr, parents, self_, .. } => {
            l.tpd.get_mut(t).tree = Tree::Template { constr, parents, self_, body: stats }
        }
        _ => unreachable!("a block or template"),
    }
    Ok(())
}

/// The block or template each class definition of a unit is a statement of, the first in
/// `subtrees` order, found at first use.
#[derive(Default)]
pub struct Enclosing(Option<FxHashMap<TNodeId, TNodeId>>);

impl Enclosing {
    /// Finds the block or template of unit `root` that class definition `td` is a statement of.
    fn of(&mut self, l: &Lower, root: TNodeId, td: TNodeId) -> Option<TNodeId> {
        let has = |t: TNodeId| stats_of(l, t).is_some_and(|s| l.tpd.items(s).contains(&td));
        let found = self.0.get_or_insert_with(|| {
            let mut found = FxHashMap::default();
            for t in subtrees(l.tpd, root) {
                for &s in stats_of(l, t).map_or(&[][..], |s| l.tpd.items(s)) {
                    if matches!(l.tpd.tree(s), Tree::TypeDef { .. }) {
                        found.entry(s).or_insert(t);
                    }
                }
            }
            found
        });
        let known = found.get(&td).copied().filter(|&t| has(t));
        known.or_else(|| subtrees(l.tpd, root).into_iter().find(|&t| has(t)))
    }
}

/// The statements of `t` if a block or template.
fn stats_of(l: &Lower, t: TNodeId) -> Option<typer::tpd::List> {
    match *l.tpd.tree(t) {
        Tree::Block { stats, .. } | Tree::Template { body: stats, .. } => Some(stats),
        _ => None,
    }
}

/// Hoists the arguments of superclass call `call`, a block defining values `lifted` and those
/// of its statements (dotty's `hoistSuperArgsFromCall`).
fn from_call(l: &mut Lower, h: &mut Hoister, call: TNodeId, lifted: &mut Vec<SymbolId>) {
    match *l.tpd.tree(call) {
        Tree::Block { stats, expr } => {
            for stat in l.tpd.items(stats).to_vec() {
                if let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(stat) {
                    if needs_hoist(l, rhs) {
                        h.refused = Some(l.tpd.span(stat));
                    }
                    lifted.extend(l.tpd.sym(stat));
                    continue;
                }
                let Tree::ValDef { name, tpt, rhs: Some(rhs) } = *l.tpd.tree(stat) else { continue };
                if needs_hoist(l, rhs) {
                    let at = Span::at(l.tpd.span(rhs).end());
                    let rhs = hoist(l, h, rhs, lifted, at);
                    l.tpd.get_mut(stat).tree = Tree::ValDef { name, tpt, rhs: Some(rhs) };
                }
                lifted.extend(l.tpd.sym(stat));
            }
            from_call(l, h, expr, lifted);
        }
        Tree::Apply { fun, args } => {
            from_call(l, h, fun, lifted);
            let mut items = l.tpd.items(args).to_vec();
            let (mut end, mut changed) = (l.tpd.span(fun).end(), false);
            for arg in &mut items {
                if let Tree::Typed { expr, tpt } = *l.tpd.tree(*arg)
                    && l.u.is_class_named(l.tpd.tpe(tpt), tasty::defn::REPEATED)
                    && needs_hoist(l, expr)
                {
                    let call = hoist(l, h, expr, lifted, Span::at(end));
                    l.tpd.get_mut(*arg).tree = Tree::Typed { expr: call, tpt };
                } else if needs_hoist(l, *arg) {
                    *arg = hoist(l, h, *arg, lifted, Span::at(end));
                    changed = true;
                } else if l.tpd.span(*arg).exists() {
                    end = end.max(l.tpd.span(*arg).end());
                }
            }
            if changed {
                let args = l.tpd.list(&items);
                l.tpd.get_mut(call).tree = Tree::Apply { fun, args };
            }
        }
        _ => {}
    }
}

/// Whether superclass constructor argument `arg` defines methods, lazy values or classes or creates
/// instances of classes that are not static (dotty's `needsHoist`, which leaves lazy values).
fn needs_hoist(l: &mut Lower, arg: TNodeId) -> bool {
    subtrees(l.tpd, arg).into_iter().any(|t| match *l.tpd.tree(t) {
        Tree::DefDef { .. } | Tree::Template { .. } => true,
        Tree::ValDef { .. } => l.tpd.sym(t).is_some_and(|s| has(l.u, s, LAZY)),
        Tree::New { tpt } => {
            let tpe = l.tpd.tpe(tpt);
            l.u.class_symbol(tpe).is_some_and(|c| !is_static(l.u, c))
        }
        _ => false,
    })
}

/// The method type of value parameters `typed` and `result` abstracted over the type parameters
/// of `class`, as a hoisted method takes those of the constructor (dotty's `replaceResult` of
/// `constr.info`); the result only for the `primary` constructor, whose type parameters are the
/// class's (dotty's `origParams`).
fn polymorphic_in_class_params(
    l: &mut Lower,
    class: SymbolId,
    typed: &[(NameId, TypeId)],
    (result, primary): (TypeId, bool),
) -> TypeId {
    let tparams = l.u.type_params(class);
    let method = |l: &mut Lower, typed: &[(NameId, TypeId)], result| {
        let binder = l.u.fresh_binder();
        l.u.intern_method(binder, typed, result, false, false)
    };
    if tparams.is_empty() {
        return method(l, typed, result);
    }
    let binder = l.u.fresh_binder();
    let refs: Vec<TypeId> =
        (0..tparams.len()).map(|i| l.u.intern_type(Type::Param(binder, i as u32))).collect();
    let abstracted = |l: &mut Lower, t: TypeId| {
        l.u.map_type(t, &mut |u, part| {
            let s = match *u.ty(part) {
                Type::Sym(_, s) => s,
                Type::TypeRef(..) => u.resolve_ref(part)?,
                _ => return None,
            };
            tparams.iter().position(|&p| p == s).map(|i| refs[i])
        })
    };
    let params: Vec<_> = tparams
        .iter()
        .map(|&p| {
            let bounds = l.u.info(p);
            (l.u.interned_name(p), abstracted(l, bounds))
        })
        .collect();
    let typed: Vec<_> = typed.iter().map(|&(name, t)| (name, abstracted(l, t))).collect();
    let result = if primary { abstracted(l, result) } else { result };
    let info = method(l, &typed, result);
    l.u.intern_poly(binder, &params, info)
}

/// Hoists argument `arg` of the superclass constructor call of `h` into a method taking the
/// constructor's parameters and `lifted`, spanning the constructor's point and the argument
/// if the constructor has value or type parameters, else the argument; the call of it at `span`.
fn hoist(l: &mut Lower, h: &mut Hoister, arg: TNodeId, lifted: &[SymbolId], span: Span) -> TNodeId {
    let (class, constr) = (h.class, h.constr);
    if lifted.iter().any(|&s| l.u.symbol(s).kind == Kind::Def) {
        h.refused = Some(l.tpd.span(arg));
    }
    let mut originals = params(l, constr);
    originals.extend(lifted);
    let name = fresh(l, class, &name_kinds::super_arg_base(&l.u.symbol(class).name));
    let flags = Flags::default().with(PRIVATE).with(SYNTHETIC);
    let (flags, owner) = match h.nested {
        true => (flags, l.u.symbol(class).owner.expect("a nested class's owner")),
        false => (flags.with(STATIC), class),
    };
    let m = l.u.define(symbol(&name, Kind::Def, owner, flags));
    let mut params = Vec::new();
    for &p in &originals {
        let name = l.u.symbol(p).name.clone();
        let q = l.u.define(symbol(&name, Kind::Param, m, Flags::default()));
        let info = l.u.info(p);
        l.u.set_info(q, info);
        params.push(q);
    }
    let result = super::by_name::argument_type(l, arg);
    let typed: Vec<_> = params.iter().map(|&p| (l.u.interned_name(p), l.u.info(p))).collect();
    let ctor = l.tpd.sym(constr);
    let primary = ctor.is_some() && l.u.decls_named(class, nme::CONSTRUCTOR).first() == ctor.as_ref();
    let info = polymorphic_in_class_params(l, class, &typed, (result, primary));
    l.u.set_info(m, info);
    let at = l.tpd.span(arg);
    let args: Vec<TNodeId> = originals.iter().map(|&p| l.ident(p, span)).collect();
    let fun = match h.local {
        true => l.ident(m, span),
        false => {
            let this = l.this(owner, span);
            l.select(this, m, span)
        }
    };
    let call = l.apply(fun, &args, result, span);
    let defined: Vec<SymbolId> = subtrees(l.tpd, arg)
        .into_iter()
        .filter(|&t| {
            matches!(l.tpd.tree(t), Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. })
        })
        .filter_map(|t| l.tpd.sym(t))
        .collect();
    for t in subtrees(l.tpd, arg) {
        let Some(s) = l.tpd.sym(t) else { continue };
        let reference = matches!(l.tpd.tree(t), Tree::Ident { .. });
        if let Some(i) = originals.iter().position(|&p| p == s).filter(|_| reference) {
            let tpe = type_ref(l.u, params[i]);
            let node = l.tpd.get_mut(t);
            (node.sym, node.tpe) = (Some(params[i]), Some(tpe));
        }
    }
    super::reown::reown_outermost(l, &defined, m);
    let ctor_at = l.tpd.span(constr);
    l.coords.insert(m, ctor_at);
    if let Some(ctor) = l.tpd.sym(constr) {
        l.super_args.insert(m, ctor);
    }
    let param_defs: Vec<TNodeId> = params.iter().map(|&p| l.param_def(p, ctor_at)).collect();
    let tpt = l.type_tree(result, at);
    let none = params.is_empty() && l.u.type_params(class).is_empty();
    let def_at = match none || !ctor_at.exists() {
        true => at.to_synthetic(),
        false => Span::at(ctor_at.point()).union(at).to_synthetic(),
    };
    let def = l.method_def(m, &param_defs, tpt, arg, def_at);
    h.defs.push(def);
    call
}

/// The value parameters of constructor definition `constr`.
fn params(l: &Lower, constr: TNodeId) -> Vec<SymbolId> {
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(constr) else { return Vec::new() };
    let clauses = l.tpd.clause_items(paramss);
    let defs = clauses.iter().flat_map(|&c| l.tpd.items(c));
    defs.filter(|&&p| matches!(l.tpd.tree(p), Tree::ValDef { .. })).filter_map(|&p| l.tpd.sym(p)).collect()
}
