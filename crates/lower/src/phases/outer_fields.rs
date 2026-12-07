// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/DropOuterAccessors.scala
//   compiler/src/dotty/tools/dotc/transform/ExplicitOuter.scala
//! The enclosing instance a class holds: a leading constructor parameter `$outer`, a field and an
//! accessor `C$$$outer()`; its references to enclosing instances read the parameter in
//! constructor code, else the field. An anonymous local class has the field only where its
//! methods read it and the accessor only where called (dotty's `DropOuterAccessors`).

use super::explicit_outer::{AccessorlessOuter, OuterInstance};
use super::explicit_outer::{outer_accessor, outer_accessor_name, outer_prefix, outer_this, terms};
use super::local_free::is_local;
use super::local_outer::is_anonymous;
use super::outer_members::{accessor, accessor_span, add_late_accessor, append_field, field, field_def};
use super::outer_traits::outer_class;
use super::walk::children;
use crate::definitions::{symbol, type_ref};
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::nme;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::{FIELDaccessor, LAZY};
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Template, Tree};

/// Gives class definition `td` of `class` its constructor parameter for the instance of `outer`.
pub fn declare(l: &mut Lower, td: TNodeId, class: SymbolId, outer: SymbolId) {
    let Template { constr, .. } = l.tpd.class_template(td).expect("a class definition");
    let tpe = type_ref(l.u, outer);
    let ctor = l.tpd.sym(constr).expect("a constructor's symbol");
    let param = l.u.define(symbol(nme::OUTER, Kind::Param, ctor, Flags::default()));
    l.u.set_info(param, tpe);
    super::leading_params::add_params(l, constr, ctor, &[param]);
    if l.backend == crate::Backend::Js {
        super::leading_params::place_params(l, constr, &[syntax::ast::Span::NONE]);
    }
    l.outers.instances.insert(class, OuterInstance { field: None, param });
    super::outer_ctors::declare(l, td, class);
}

/// Makes the references of class definition `td` of `class` to enclosing instances read its
/// parameter or field, and adds the field and accessor it needs.
pub fn rewrite(l: &mut Lower, td: TNodeId, class: SymbolId) -> Result<()> {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else {
        unreachable!("a template")
    };
    let anonymous = is_local(l, class) && is_anonymous(l, class);
    let stats = l.tpd.items(body).to_vec();
    let parent_args = l.tpd.items(parents).to_vec();
    for &stat in stats.iter().chain(&parent_args) {
        if matches!(l.tpd.tree(stat), Tree::TypeDef { .. }) {
            continue;
        }
        let method = match (l.tpd.tree(stat), l.tpd.sym(stat)) {
            (Tree::DefDef { .. }, Some(s)) => !has(l.u, s, FIELDaccessor) || has(l.u, s, LAZY),
            _ => false,
        };
        let all = terms(l, stat, false);
        let mut parents: Option<FxHashMap<TNodeId, TNodeId>> = None;
        for &t in &all {
            let t = outer_prefix(l, t, class).unwrap_or(t);
            let Some(chain) = outer_this(l, t, class) else { continue };
            let parents = parents.get_or_insert_with(|| {
                all.iter().flat_map(|&p| children(l.tpd, p).into_iter().map(move |c| (c, p))).collect()
            });
            let span = parents.get(&t).and_then(|&p| l.after_siblings(p, t)).unwrap_or(l.tpd.span(t));
            let start = if let Some(p) = super::outer_ctors::param(l, stat) {
                l.ident(p, span)
            } else if method {
                let this = l.this(class, span);
                let field = field(l, class);
                l.select(this, field, span)
            } else {
                let param = l.outers.instances[&class].param;
                l.ident(param, span)
            };
            let read = through(l, start, &chain, span, true)?;
            l.copy_node(t, read);
        }
    }
    let with_accessor = !anonymous || l.outers.accessors.contains_key(&class);
    if with_accessor {
        field(l, class);
    } else {
        let accessor_name = outer_accessor_name(l, class);
        l.outers.accessorless.insert(class, AccessorlessOuter { def: td, accessor_name });
    }
    let Some(field) = l.outers.instances[&class].field else { return Ok(()) };
    let at = accessor_span(l, td);
    let mut stats = stats;
    let trait_accessor =
        |s: &TNodeId| l.tpd.sym(*s).and_then(|s| l.unexpanded.get(&s)).is_some_and(|n| n == nme::OUTER);
    let index = stats.iter().position(trait_accessor).unwrap_or(stats.len());
    let mut own = vec![field_def(l, field, Span::at(l.tpd.span(td).point()))];
    if with_accessor {
        own.push(accessor(l, class, field, at));
    }
    stats.splice(index..index, own);
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    Ok(())
}

/// `start`, the instance of the first class of `chain`, then the outer accessors to the last;
/// those of anonymous local classes only if `define`, before their definitions are rewritten, or
/// added to their rewritten definitions.
fn through(l: &mut Lower, start: TNodeId, chain: &[SymbolId], span: Span, define: bool) -> Result<TNodeId> {
    let mut read = start;
    for pair in chain.windows(2) {
        if !define && !l.outers.accessors.contains_key(&pair[0]) {
            add_late_accessor(l, pair[0]);
        }
        let defined = define || l.outers.accessors.contains_key(&pair[0]);
        if is_local(l, pair[0]) && is_anonymous(l, pair[0]) && !defined {
            return unsupported(span, "classes in anonymous classes using the enclosing instance");
        }
        if !defined && !is_local(l, pair[0]) && outer_class(l, pair[0]).is_none() {
            return unsupported(span, "lifted classes using the enclosing instance they lost");
        }
        let accessor = outer_accessor(l, pair[0]);
        let fun = l.select(read, accessor, span);
        let tpe = type_ref(l.u, pair[1]);
        read = l.apply(fun, &[], tpe, span);
    }
    Ok(read)
}

/// The instance of `target` enclosing `class` of definition `td` read in a method of `class` if
/// `in_method`, else in its constructor, adding the field it reads, or of a trait through its
/// accessor; fails where `class` holds no instance.
pub fn outer_path(
    l: &mut Lower,
    (td, class): (TNodeId, SymbolId),
    target: SymbolId,
    in_method: bool,
    span: Span,
) -> Result<TNodeId> {
    let refused = "local classes calling local methods that use the enclosing instance";
    let accessor = l.outers.accessors.get(&class).copied().filter(|_| l.u.is_trait(class));
    let chain = match accessor {
        Some(a) => {
            let info = l.u.info(a);
            let first = l.u.class_symbol(l.u.result_type(info)).expect("an outer class");
            let rest = super::explicit_outer::outer_chain(l, first, target);
            if first == target { Some(vec![first]) } else { rest.map(|r| [vec![first], r].concat()) }
        }
        None => super::explicit_outer::outer_chain(l, class, target),
    };
    let Some(chain) = chain else {
        return unsupported(span, refused);
    };
    let start = match l.outers.instances.get(&class).copied() {
        Some(OuterInstance { field: had, .. }) if in_method => {
            let f = field(l, class);
            if had.is_none() {
                append_field(l, td, f);
            }
            let this = l.this(class, span);
            l.select(this, f, span)
        }
        Some(i) => l.ident(i.param, span),
        None => {
            let Some(accessor) = accessor else { return unsupported(span, refused) };
            let this = l.this(class, span);
            let fun = l.select(this, accessor, span);
            let tpe = type_ref(l.u, chain[0]);
            l.apply(fun, &[], tpe, span)
        }
    };
    through(l, start, &chain, span, false)
}
