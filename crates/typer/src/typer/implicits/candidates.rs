// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! Implicit members of classes, and references to implicits.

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
    /// Whether it is from the implicit scope of a type, not from the context.
    pub of_type: bool,
}

impl Candidate {
    /// Creates the candidate `sym`, referenced through `prefix`, of the context.
    pub fn new(sym: SymbolId, prefix: Option<TypeId>) -> Self {
        Candidate { sym, prefix, of_type: false }
    }

    /// Creates the candidate `sym`, referenced through `prefix`, of the implicit scope of a type.
    pub fn of_type(sym: SymbolId, prefix: Option<TypeId>) -> Self {
        Candidate { sym, prefix, of_type: true }
    }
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

/// Tells whether the completion of `s` has begun and not ended.
pub fn is_completing(t: &Typer<'_>, s: SymbolId) -> bool {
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
