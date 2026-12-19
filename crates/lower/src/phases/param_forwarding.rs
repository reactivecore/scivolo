// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ParamForwarding.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! dotty's `ParamForwarding` with `PostTyper.forwardParamAccessors`: a private class parameter
//! the superclass call passes to the like-named parameter of the superclass becomes
//! `private def x$accessor = super.x`, `x` the first accessor up the chain the class can reach.

use super::walk::children;
use crate::Lower;
use crate::definitions::symbol;
use crate::symbols::has;
use names::name_kinds;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::tags::{FIELDaccessor, MUTABLE, PARAMalias, PARAMsetter, PRIVATE, PRIVATEqualified, STABLE};
use tasty::{Kind, SymbolId, Type};
use typer::tpd::{TNodeId, Template, Tree};

/// A parameter accessor `sym` defined by `stat` of class definition `td`, and the accessor of a
/// superclass it forwards to.
struct Forward {
    td: TNodeId,
    stat: TNodeId,
    sym: SymbolId,
    alias: SymbolId,
}

/// Makes the class parameters of `classes` of unit `root` forwarders where dotty does, but not
/// those of JS classes on Scala.js, which keep their fields.
pub fn transform(l: &mut Lower, root: TNodeId, classes: &[TNodeId]) {
    let scala_classes: Vec<TNodeId> =
        classes.iter().copied().filter(|&td| !l.tpd.sym(td).is_some_and(|c| is_js_class(l, c))).collect();
    let candidates: Vec<(TNodeId, TNodeId, SymbolId)> = scala_classes
        .iter()
        .flat_map(|&td| super_param_aliases(l, td).into_iter().map(move |(s, y)| (td, s, y)))
        .collect();
    let aliases: FxHashSet<SymbolId> = candidates.iter().map(|&(_, _, s)| s).collect();
    let forwards: Vec<Forward> = candidates
        .into_iter()
        .filter_map(|(td, stat, sym)| {
            let class = l.tpd.sym(td)?;
            let alias = inherited_accessor(l, sym, class, &aliases)?;
            Some(Forward { td, stat, sym, alias })
        })
        .collect();
    let mut redirects = Redirects::default();
    for f in forwards {
        forward(l, &f, &mut redirects);
    }
    if !redirects.to.is_empty() {
        redirect(l, root, &redirects);
    }
}

/// Tells whether `c` is a JS class on Scala.js.
fn is_js_class(l: &mut Lower, c: SymbolId) -> bool {
    l.backend == crate::Backend::Js
        && l.u.linearization(c).iter().any(|&b| l.is_known(b, crate::Known::JsAny))
}

/// The accessors replaced by forwarders, and the superclass calls where each stays.
#[derive(Default)]
struct Redirects {
    /// The forwarder of each replaced accessor.
    to: FxHashMap<SymbolId, SymbolId>,
    /// The replaced accessors of the class of each superclass call.
    kept_in: FxHashMap<TNodeId, Vec<SymbolId>>,
}

/// Whether `s` is a forwarder `x$accessor` of a class parameter.
pub fn is_forwarder(l: &Lower, s: SymbolId) -> bool {
    l.u.symbol(s).kind == Kind::Def && has(l.u, s, PARAMsetter) && !has(l.u, s, FIELDaccessor)
}

/// The name of the class parameter of parameter accessor `s`.
pub fn param_name<'a>(l: &'a Lower, s: SymbolId) -> &'a str {
    let name = &l.u.symbol(s).name;
    let parameter = is_forwarder(l, s).then(|| name.strip_suffix(name_kinds::PARAM_ACCESSOR_SUFFIX));
    parameter.flatten().unwrap_or(name)
}

/// The definitions and symbols of the parameter accessors of class definition `td` that alias
/// its superclass's.
fn super_param_aliases(l: &mut Lower, td: TNodeId) -> Vec<(TNodeId, SymbolId)> {
    let Some(template) = l.tpd.class_template(td) else { return Vec::new() };
    typer::pickle::super_param_aliases(l.u, l.tpd, &template)
}

/// The parameter accessor of the superclass of `sym`'s class that `class` reaches through
/// `super`, following the chain of `aliases` (dotty's `inheritedAccessor`).
fn inherited_accessor(
    l: &mut Lower,
    sym: SymbolId,
    class: SymbolId,
    aliases: &FxHashSet<SymbolId>,
) -> Option<SymbolId> {
    let owner = l.u.symbol(sym).owner?;
    let superclass = superclass(l, owner)?;
    let name = l.u.symbol(sym).name.clone();
    let decls = l.u.decls_named(superclass, &name);
    let is_accessor = |l: &Lower, c| has(l.u, c, PARAMsetter) || l.u.symbol(c).kind == Kind::Param;
    let candidate = decls.into_iter().find(|&c| is_accessor(l, c) && !has(l.u, c, MUTABLE))?;
    if !has(l.u, candidate, PRIVATE) && is_accessible(l, candidate, class) {
        Some(candidate)
    } else if aliases.contains(&candidate) || has(l.u, candidate, PARAMalias) {
        inherited_accessor(l, candidate, class, aliases)
    } else {
        None
    }
}

fn superclass(l: &mut Lower, c: SymbolId) -> Option<SymbolId> {
    let parent = *l.u.parents(c).first()?;
    l.u.class_symbol(parent).filter(|&s| !l.u.is_trait(s))
}

/// Whether non-private `m` is accessible in `class`: inside its qualifier if it has one.
pub fn is_accessible(l: &mut Lower, m: SymbolId, class: SymbolId) -> bool {
    if !has(l.u, m, PRIVATEqualified) {
        return true;
    }
    let Some(within) = l.u.access_qualifier(m) else { return true };
    std::iter::successors(Some(class), |&c| l.u.symbol(c).owner).any(|c| c == within)
}

/// Replaces `f.stat` by `private def x$accessor = super.x` and adds to `redirects` that the
/// references to `f.sym` but in its class's superclass call refer to it.
fn forward(l: &mut Lower, f: &Forward, redirects: &mut Redirects) {
    let class = l.u.symbol(f.sym).owner.expect("a parameter accessor's class");
    let span = l.tpd.span(f.stat);
    let name = name_kinds::param_accessor(&l.u.symbol(f.sym).name);
    let flags = l.u.symbol(f.sym).flags.with(STABLE);
    let acc = l.u.define(symbol(&name, Kind::Def, class, flags));
    let info = l.u.info(f.sym);
    l.u.set_info(acc, info);
    let parent = l.u.parents(class)[0];
    let sup = l.super_(class, parent, span);
    let sel = l.select(sup, f.alias, span);
    let tpt = l.type_tree(info, span);
    let def = l.build().def_def(acc, &[], tpt, Some(sel), span);
    l.u.unenter(f.sym);
    let Some(Template { parents, body, .. }) = l.tpd.class_template(f.td) else { unreachable!("a class") };
    let first = l.tpd.items(parents).first().copied();
    let superclass_call = first.filter(|&p| !super::trait_params::calls_trait(l, p));
    let stats: Vec<TNodeId> = l.tpd.items(body).iter().map(|&s| if s == f.stat { def } else { s }).collect();
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(f.td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, .. } = *l.tpd.tree(template) else {
        unreachable!("a template")
    };
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    redirects.to.insert(f.sym, acc);
    if let Some(call) = superclass_call {
        redirects.kept_in.entry(call).or_default().push(f.sym);
    }
}

/// Makes the references under `t` to the accessors of `redirects` refer to their forwarders,
/// but those in the superclass calls they are kept in.
fn redirect(l: &mut Lower, t: TNodeId, redirects: &Redirects) {
    let mut kept: Vec<Vec<SymbolId>> = vec![Vec::new()];
    let mut todo = vec![(t, 0)];
    while let Some((t, mut within)) = todo.pop() {
        if let Some(syms) = redirects.kept_in.get(&t) {
            let mut inner = kept[within].clone();
            inner.extend(syms);
            kept.push(inner);
            within = kept.len() - 1;
        }
        todo.extend(children(l.tpd, t).into_iter().map(|c| (c, within)));
        let Some(from) = l.tpd.sym(t) else { continue };
        let Some(&to) = redirects.to.get(&from).filter(|_| !kept[within].contains(&from)) else { continue };
        let name = l.term_name(&l.u.symbol(to).name.clone());
        let tree = match *l.tpd.tree(t) {
            Tree::Ident { .. } => Tree::Ident { name },
            Tree::Select { qualifier, .. } => Tree::Select { qualifier, name },
            _ => continue,
        };
        let tpe = match l.tpd.get(t).tpe.and_then(|tpe| l.u.sym_ref(tpe)) {
            Some((prefix, s)) if s == from => Some(l.u.intern_type(Type::Sym(prefix, to))),
            _ => l.tpd.get(t).tpe,
        };
        let node = l.tpd.get_mut(t);
        (node.tree, node.sym, node.tpe) = (tree, Some(to), tpe);
    }
}
