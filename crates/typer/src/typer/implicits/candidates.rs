// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! Implicit members of classes and imports, and references to them.

use super::super::paths::MAX_PATH_DEPTH;
use super::super::{Refusal, Typer};
use super::member_names::in_member_name_order;
use crate::ctx::Ctx;
use crate::symbols::Completion;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId};

/// An implicit value or method and the prefix it is referenced through.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Candidate {
    pub sym: SymbolId,
    pub prefix: Option<TypeId>,
}

/// The implicit members of class `c` and its base classes, the private ones of `c` if
/// `own_private`, those `c` has another member in place of left out. Recorded in
/// `ImplicitMemos::members` once none of these classes is completing.
pub fn implicit_members(t: &mut Typer<'_>, c: SymbolId, own_private: bool) -> Vec<SymbolId> {
    if let Some(members) = t.implicit_memos.members.get(&(c, own_private)) {
        return members.clone();
    }
    t.complete(c);
    let lin = t.u.linearization(c);
    let mut members = implicit_decls(t, c, &lin, own_private);
    members.retain(|&d| !t.is_hidden_member(c, &lin, d));
    in_member_name_order(t, c, &mut members);
    if !lin.iter().any(|&b| is_completing(t, b)) {
        t.implicit_memos.members.insert((c, own_private), members.clone());
    }
    members
}

/// Whether the completion of `s` has begun and not ended.
fn is_completing(t: &Typer<'_>, s: SymbolId) -> bool {
    matches!(t.syms.completions.get(&s), Some(Completion::Completing(_)))
}

/// The implicit members of `this` in class `c`: `implicit_members` with the private ones of
/// `c`, and with a given self type those of its classes too, those the self type has another
/// member in place of left out.
pub fn this_implicit_members(t: &mut Typer<'_>, c: SymbolId) -> Vec<SymbolId> {
    t.complete(c);
    if t.u.given_self_type(c).is_none() {
        return implicit_members(t, c, true);
    }
    let mut classes = t.u.linearization(c);
    for b in t.u.self_type_bases(c) {
        if !classes.contains(&b) {
            classes.push(b);
        }
    }

    let mut members = implicit_decls(t, c, &classes, true);
    members.retain(|&d| !t.is_hidden_in_this(c, &classes, d));
    in_member_name_order(t, c, &mut members);
    members
}

/// The implicit members classes `classes` declare, the private ones only of `c` if `own_private`.
fn implicit_decls(t: &mut Typer<'_>, c: SymbolId, classes: &[SymbolId], own_private: bool) -> Vec<SymbolId> {
    let mut out = Vec::new();
    for &base in classes {
        t.complete(base);
        for d in t.u.decls(base).unwrap_or_default() {
            let s = t.u.symbol(d);
            if s.is_implicit() && (own_private && base == c || !s.is_private()) && !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

/// The implicits import `i` makes visible, with the names they are visible under: implicit
/// members by a wildcard, both by `given`, either by name; a wildcard import drops the names
/// it renames. Recorded in `ImplicitMemos::imported` once no imported class is completing.
pub fn imported_implicits(t: &mut Typer<'_>, i: usize) -> Result<Vec<(Candidate, String)>, Refusal> {
    if let Some(cands) = t.implicit_memos.imported.get(&i) {
        return Ok(cands.clone());
    }
    let Some(info) = t.import_info(i) else { return Ok(Vec::new()) };
    let qual = info.qual;
    let names: Vec<(String, String)> =
        info.selectors.iter().map(|s| (s.name.clone(), s.rename.clone())).collect();
    let Some(site) = t.import_site(qual) else { return Ok(Vec::new()) };
    let class_of_value = |t: &mut Typer<'_>| {
        let widened = t.u.widen(qual);
        refined_class(t, widened)
    };
    let classes = match t
        .u
        .module_class(site)
        .or_else(|| t.u.symbol(site).is_class().then_some(site))
        .or_else(|| class_of_value(t))
    {
        Some(class) => vec![class],
        None if t.u.symbol(site).is_package() => {
            let objects = t.u.package_objects(site);
            objects.map_err(|_| Refusal::gap("implicit import from an unreadable package object"))?
        }
        None if t.u.symbol(site).is_term() => {
            return Err(Refusal::gap("implicit import from a value of no class type"));
        }
        None => return Ok(Vec::new()),
    };
    for &class in &classes {
        for (name, _) in names.iter().filter(|(n, _)| !n.is_empty() && n != nme::WILDCARD) {
            for m in t.class_members(class, name) {
                if is_completing(t, m) {
                    return Err(Refusal::gap("implicit search through a definition being completed"));
                }
            }
        }
    }
    let wildcard = names.iter().any(|(n, _)| n == nme::WILDCARD);
    let givens = names.iter().any(|(n, _)| n.is_empty());
    let settled = !classes.iter().any(|&c| is_completing(t, c));
    let mut out = Vec::new();
    let members: Vec<_> = classes.into_iter().flat_map(|c| implicit_members(t, c, true)).collect();
    for sym in members {
        let name = t.u.symbol(sym).name.clone();
        let given = t.u.symbol(sym).is_given();
        let excluded = (wildcard || givens) && names.iter().any(|(n, r)| *n == name && *r != name);
        let named = names.iter().find(|(n, r)| *n == name && r != nme::WILDCARD).map(|(_, r)| r.clone());
        let wild = if givens { t.imports_given(i, sym) } else { !given && wildcard };
        if !excluded && (named.is_some() || wild) {
            out.push((Candidate { sym, prefix: Some(qual) }, named.unwrap_or(name)));
        }
    }
    if settled {
        t.implicit_memos.imported.insert(i, out.clone());
    }
    Ok(out)
}

/// The class of `tpe` under its refinements if they refine only members of it, as the type of a
/// value of an anonymous class has them.
fn refined_class(t: &mut Typer<'_>, mut tpe: TypeId) -> Option<SymbolId> {
    let mut names = Vec::new();
    loop {
        match *t.u.ty(tpe) {
            Type::Refined(parent, name, _) => {
                names.push(name);
                tpe = parent;
            }
            Type::Rec(_, inner) => tpe = inner,
            _ => break,
        }
    }
    let class = t.u.class_symbol(tpe)?;
    let names: Vec<String> = names.into_iter().map(|n| t.u.name(n).to_owned()).collect();
    names.iter().all(|n| !t.class_members(class, n).is_empty()).then_some(class)
}

/// A reference to candidate `c` at `span` from `ctx` (dotty's `tpd.ref`): an identifier, or a
/// selection from `this`; a misfit if `c` is inaccessible and not javalib's, or javalib's
/// inaccessible and would need an inline accessor, or if `c` is a Scala 2 macro.
pub fn candidate_ref(t: &mut Typer<'_>, c: Candidate, span: Span, ctx: Ctx) -> Result<TNodeId, Refusal> {
    t.check_scala2_macro_candidate(c.sym, super::misfits::SCALA2_MACRO)?;
    macro_candidate_ref(t, c, span, ctx)
}

/// Builds the reference `candidate_ref` does, also to a Scala 2 macro, which the caller fails by
/// `check_scala2_macro_candidate` once its implicit arguments are found.
pub fn macro_candidate_ref(
    t: &mut Typer<'_>,
    c: Candidate,
    span: Span,
    ctx: Ctx,
) -> Result<TNodeId, Refusal> {
    let javalib = !t.syms.is_script(c.sym) && in_jdk(t.u, c.sym);
    let accessible = t.is_accessible_from(c.sym, c.prefix, ctx);
    if !accessible && (!javalib || t.needs_inline_accessor(c.sym, ctx)) {
        return Err(super::misfits::INACCESSIBLE);
    }
    let owner = t.u.symbol(c.sym).owner.filter(|&o| t.u.is_class(o));
    let owner_object = owner.filter(|&o| crate::defn::is_named_package_object(t.u, o));
    let package = c.prefix.map(|p| crate::defn::package_ref(t.u, p));
    let direct = c.prefix.zip(package).is_some_and(|(p, package)| match *t.u.ty(package) {
        Type::Package(_) => crate::defn::selected_package_object(t.u, p, c.sym).is_some(),
        Type::This(c) => owner_object.is_some() && t.u.class_symbol(c) == owner_object,
        _ => false,
    });
    let tpe = match direct {
        true => t.u.intern_type(Type::Sym(c.prefix, c.sym)),
        false => t.types().ref_type(c.prefix, c.sym),
    };
    let through_path = !t.term_prefix_is_elidable(c.prefix, c.sym, ctx);
    if through_path && c.prefix.and_then(|p| t.path_tree_from(p, span, MAX_PATH_DEPTH, Some(ctx))).is_none() {
        return Err(Refusal::gap("implicit through a path"));
    }
    Ok(t.ref_(c.prefix, c.sym, tpe, span, ctx))
}

/// Tells whether `s` is in package `java` or below it, where javalib defines its classes.
fn in_jdk(u: &tasty::Universe, mut s: SymbolId) -> bool {
    while let Some(o) = u.symbol(s).owner.filter(|&o| o != u.root()) {
        s = o;
    }
    u.symbol(s).name == nme::JAVA
}
