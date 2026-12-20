// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Getters.scala
//   compiler/src/dotty/tools/dotc/transform/InterceptedMethods.scala
//! dotty's `Getters` on assignments: an assignment to a variable but an extern one or a Java
//! field becomes a call of its setter; and the span `InterceptedMethods` gives `!=`.

use super::getters::is_setter;
use crate::symbols::{has, is_extern, is_java_field};
use crate::{Lower, Result, unsupported};
use tasty::tags::{FIELDaccessor, LOCAL, MUTABLE, PRIVATE, TRAIT};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Makes each assignment to a variable in class definition `td` a call of its setter.
pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    let mut todo = vec![td];
    while let Some(t) = todo.pop() {
        todo.extend(super::walk::children(l.tpd, t));
        if let Tree::Apply { fun, .. } = *l.tpd.tree(t) {
            any_ne_span(l, fun);
        }
        let Tree::Assign { lhs, rhs } = *l.tpd.tree(t) else { continue };
        if let Some(trait_) = l.tpd.sym(lhs).and_then(|s| library_trait_var(l, s)) {
            super::library_traits::prepare(l, trait_);
        }
        let var = l.tpd.sym(lhs).filter(|&s| {
            has(l.u, s, FIELDaccessor)
                || is_library_var_param(l, s) && !is_private_local_field(l, s) && !l.is_moved_static(s)
        });
        let Some(var) = var.filter(|&s| !is_extern(l.u, s) && !is_java_field(l.u, s)) else {
            continue;
        };
        let owner = l.u.symbol(var).owner.expect("a variable's class");
        let setter_name = format!("{}_=", l.u.symbol(var).name);
        let setter = l.u.decls_named(owner, &setter_name).into_iter().find(|&s| is_setter(l, s));
        let span = l.tpd.span(t);
        let Some(setter) = setter else {
            return unsupported(span, "an assignment to a value without a setter");
        };
        let fun = match *l.tpd.tree(lhs) {
            Tree::Select { qualifier, .. } => {
                let at = l.tpd.span(qualifier);
                l.select(qualifier, setter, if at.exists() { at.to_synthetic() } else { l.tpd.span(lhs) })
            }
            _ => {
                let s = l.tpd.span(rhs);
                let at = if s.exists() { s.with_point(s.start()) } else { l.tpd.span(lhs) };
                match this_prefix(l, lhs) {
                    Some(c) => {
                        let this = l.this(c, at);
                        l.select(this, setter, at)
                    }
                    None => l.ident(setter, at),
                }
            }
        };
        let args = l.tpd.list(&[rhs]);
        l.tpd.get_mut(t).tree = Tree::Apply { fun, args };
    }
    Ok(())
}

/// The class `C` if reference `id`'s prefix is `C.this` (dotty's `desugarIdentPrefix`).
fn this_prefix(l: &mut Lower, id: TNodeId) -> Option<SymbolId> {
    let (prefix, _) = l.u.sym_ref(l.tpd.get(id).tpe?)?;
    let c = l.u.this_of(prefix?)?;
    l.u.class_symbol(c)
}

/// Gives `qual.!=` of `Any` the span of `qual`, as `InterceptedMethods`' `qual.==(..).!` has.
fn any_ne_span(l: &mut Lower, fun: TNodeId) {
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { return };
    let at = l.tpd.span(qualifier);
    if l.tpd.sym(fun) == Some(l.defs.any_ne) && at.exists() {
        l.tpd.get_mut(fun).span = at.to_synthetic();
    }
}

/// Whether `s` is a `var` parameter or member of a class as a library class declares it, which
/// a library inline body assigns.
fn is_library_var_param(l: &Lower, s: SymbolId) -> bool {
    let sym = l.u.symbol(s);
    let param = sym.kind == Kind::Param && sym.owner.is_some_and(|o| l.u.is_class(o));
    let member = sym.kind == Kind::Val
        && sym.tree.is_some()
        && sym.owner.is_some_and(|o| l.u.is_class(o) && !has(l.u, o, TRAIT));
    (param || member) && sym.flags.has(MUTABLE)
}

/// Whether `s` is a `private[this]` variable the getters phase kept as a field, which has no
/// setter, as `private var spent` of a class read from TASTy.
fn is_private_local_field(l: &Lower, s: SymbolId) -> bool {
    has(l.u, s, PRIVATE) && has(l.u, s, LOCAL) && l.fields.contains_key(&s)
}

/// The library trait whose `var` `s` is, if it is one.
fn library_trait_var(l: &Lower, s: SymbolId) -> Option<SymbolId> {
    let sym = l.u.symbol(s);
    let owner = sym.owner.filter(|&o| l.u.symbol(o).tree.is_some() && has(l.u, o, TRAIT))?;
    (sym.kind == Kind::Val && sym.flags.has(MUTABLE)).then_some(owner)
}
