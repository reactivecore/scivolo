// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! The proxies of a lifted local class: its leading constructor parameters and private fields
//! for the local values it uses, and the references to those values redirected to them.

use super::leading_params::add_params;
use super::local_free::{Free, is_method};
use super::local_lift::{Captured, ProxyField};
use super::nested_reads::Nested;
use crate::{Lower, Result};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// Adds to class definition `td` a leading constructor parameter of `params` for each value of
/// `free` and a private field of `fields`, at the value's definition span of `spans`, for each its
/// methods use; makes the references to them in its methods and nested classes, but to those a
/// nested local class captures itself by `nested`, read the fields and elsewhere the parameters.
pub fn add_proxies(
    l: &mut Lower,
    td: TNodeId,
    class: SymbolId,
    free: &Free,
    (fields, params): (&[SymbolId], &[SymbolId]),
    (spans, nested): (&[Span], &mut Nested),
) -> Result<()> {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else {
        unreachable!("a template")
    };
    let ctor = l.tpd.sym(constr).expect("a constructor's symbol");
    let captured = |value| Captured { holder: class, value };
    l.lifted.captured_params.extend(free.values.iter().zip(params).map(|(&v, &p)| (captured(v), p)));
    let mut field_defs = Vec::new();
    for ((&v, &field), &at) in free.in_methods.iter().zip(fields).zip(spans) {
        l.fields.insert(field, field);
        l.lifted.captured_fields.insert(captured(v), field);
        let info = l.u.info(v);
        let tpt = l.type_tree(info, Span::NONE);
        field_defs.push(l.build().val_def(field, tpt, None, at));
        let i = free.values.iter().position(|&w| w == v).expect("a free value");
        l.lifted.proxies.push(ProxyField { field, param: params[i] });
    }
    add_params(l, constr, ctor, params);
    for parent in l.tpd.items(parents).to_vec() {
        redirect(l, parent, &free.values, params, None);
    }
    for stat in l.tpd.items(body).to_vec() {
        match l.tpd.tree(stat) {
            Tree::DefDef { .. } if is_method(l, l.tpd.sym(stat)) => {
                redirect(l, stat, &free.in_methods, fields, Some(class))
            }
            Tree::TypeDef { .. } => {}
            Tree::DefDef { .. } if l.tpd.sym(stat).is_some_and(|s| l.u.is_constructor(s)) => {}
            _ => redirect(l, stat, &free.values, params, None),
        }
        super::nested_reads::redirect(l, stat, class, (&free.in_methods, fields), nested)?;
    }
    let stats: Vec<TNodeId> = field_defs.into_iter().chain(l.tpd.items(body).iter().copied()).collect();
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    Ok(())
}

/// Makes the references in `t`, outside the classes defined in it, to values `free` refer to
/// `to`, fields of `this` of `class` if given.
pub fn redirect(l: &mut Lower, t: TNodeId, free: &[SymbolId], to: &[SymbolId], class: Option<SymbolId>) {
    for s in super::explicit_outer::terms(l, t, false) {
        if !matches!(l.tpd.tree(s), Tree::Ident { .. }) {
            continue;
        }
        let Some(i) = l.tpd.sym(s).and_then(|v| free.iter().position(|&f| f == v)) else { continue };
        let span = l.tpd.span(s);
        let node = match class {
            Some(c) => {
                let this = l.this(c, span);
                l.select(this, to[i], span)
            }
            None => l.ident(to[i], span),
        };
        l.copy_node(s, node);
    }
}
