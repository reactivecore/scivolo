// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! Classes defined in blocks (dotty's `LambdaLift` for classes): each becomes a class of its
//! package named `Outer$Name$N`, taking the local values it uses as its first constructor
//! parameters, kept in private fields where its methods read them.

use super::class_moves::{Placement, lift};
use super::dependencies::{Dependencies, dependencies};
use super::leading_params::add_params;
use super::lift_names::{Caller, LocalClass, Pending, merged};
use super::local_free::{
    Free, Local, enclosing_class, free_values, is_local, is_method, is_term, lifted_into, within,
};
use super::local_lift::{constructor_calls, pass_values};
use super::local_proxies::{
    constructor, definition_order, definition_span, make_proxies, naming_key, val_def_spans,
};
use super::nested_reads::Nested;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::MUTABLE;
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Lifts the local classes among `classes` out of the blocks of unit `root`; their names and
/// those of their proxies are left to `lambda_lift`.
pub fn transform(l: &mut Lower, root: TNodeId, classes: &[TNodeId]) -> Result<Pending> {
    let all = classes;
    let mut deps = dependencies(l, root);
    let (mut locals, mut traits) = (Vec::new(), Vec::new());
    for &td in classes {
        let class = l.tpd.sym(td).expect("a class definition's symbol");
        let values = deps.of(constructor(l, td));
        let member = !l.u.is_trait(class)
            && !l.u.is_module_class(class)
            && super::explicit_outer::in_term(l, class)
            && values.iter().any(|&v| !within(l, v, class));
        let Some(owner) =
            l.u.symbol(class).owner.filter(|_| member || super::dependencies::is_local(l, class))
        else {
            continue;
        };
        let outer = enclosing_class(l, owner);
        let mut free = free_values(l, td, class, outer)?;
        free.values = values.iter().copied().filter(|&v| !member || !within(l, v, class)).collect();
        free.in_methods = deps.of(class).to_vec();
        if free.values.iter().any(|&v| has(l.u, v, MUTABLE) && !l.tail_locals.contains(&v)) {
            return unsupported(l.tpd.span(td), "local classes capturing variables");
        }
        if l.u.is_trait(class) {
            traits.push(td);
        }
        if !is_term(l, owner) && l.u.is_trait(class) {
            continue;
        }
        let in_trait = l.u.is_trait(outer) && is_local(l, outer) && uses_outside(l, &deps, class, outer);
        let named_in = if in_trait { outer } else { lifted_into(l, outer) };
        locals.push(Local { td, class, named_in, free });
    }
    let order = definition_order(l, &locals);
    let mut pending = Pending::default();
    let proxies = make_proxies(l, &locals, &mut pending);
    let calls = if locals.is_empty() { FxHashMap::default() } else { constructor_calls(l, root) };
    for (c, (fields, _)) in locals.iter().zip(&proxies) {
        let calls = calls.get(&c.class).map_or(&[][..], Vec::as_slice);
        pass_values(l, calls, c, fields, &mut pending.passed);
    }
    super::local_traits::transform(l, root, &traits, &deps, &mut pending)?;
    let logic_owners = std::mem::take(&mut deps.logic_owners);
    pending.deps = Some(deps);
    let own = locals.iter().map(|c| (c.class, (c.free.values.clone(), c.free.in_methods.clone()))).collect();
    let mut nested = Nested { own, named_in: FxHashMap::default() };
    let (mut classes, mut named) = (Vec::new(), FxHashMap::default());
    let in_methods = locals.iter().any(|c| !c.free.in_methods.is_empty());
    let js = l.backend == crate::Backend::Js;
    let val_defs = if in_methods || js { val_def_spans(l, root) } else { FxHashMap::default() };
    let mut placement = None;
    for (Local { td, class, named_in, free, .. }, (fields, params)) in locals.into_iter().zip(proxies) {
        let spans: Vec<Span> = free.in_methods.iter().map(|&v| definition_span(l, &val_defs, v)).collect();
        if !l.u.is_trait(class) {
            add_proxies(l, td, class, &free, (&fields, &params), (&spans, &mut nested))?;
            if js {
                let param_spans: Vec<Span> =
                    free.values.iter().map(|&v| definition_span(l, &val_defs, v)).collect();
                at_definitions(l, td, &param_spans);
            }
        } else if !params.is_empty() {
            super::local_traits::init_params(l, td, &free.values, &params);
        }
        let named_in = nested.named_in.get(&class).or(logic_owners.get(&class)).copied().unwrap_or(named_in);
        let member = l.u.symbol(class).owner.is_some_and(|o| !is_term(l, o));
        if free.called.iter().any(|&(f, _)| l.u.symbol(f).kind == Kind::Def) {
            let fields = free.in_methods.iter().copied().zip(fields).collect();
            let params = free.values.iter().copied().zip(params).collect();
            pending.callers.push(Caller { td, class, fields, params });
        }
        if member {
            classes.push(None);
            continue;
        }
        let (at, sequence) = naming_key(l, (all, &named), td, class);
        named.insert(class, (at, sequence));
        let placement = placement.get_or_insert_with(|| Placement::of(l, root));
        if let Some((block, index)) = lift(l, placement, td, class) {
            pending.definitions.push((block, index, free.values.clone()));
        }
        classes.push(Some((LocalClass { at, class, outer: named_in }, sequence)));
    }
    let mut sequences = [Vec::new(), Vec::new(), Vec::new()];
    for (s, sequence) in sequences.iter_mut().enumerate() {
        let mut last = None;
        for &i in &order {
            let Some((c, _)) = classes[i].as_ref().filter(|&&(_, of)| of == s) else { continue };
            let at = match last {
                Some(before) if s == 0 && c.at < before => before,
                _ => c.at,
            };
            last = Some(at);
            sequence.push((at, (i, at)));
        }
        sequence.sort_by_key(|&(at, _)| at);
    }
    for (i, at) in merged(&sequences) {
        let (c, _) = classes[i].as_ref().expect("a lifted class");
        pending.classes.push(LocalClass { at, class: c.class, outer: c.outer });
    }
    Ok(pending)
}

/// Whether `class` or what is defined in it uses a local value from outside `outer` (dotty's
/// `narrowLogicOwner` to an intermediate local trait).
fn uses_outside(l: &Lower, deps: &Dependencies, class: SymbolId, outer: SymbolId) -> bool {
    let inside = deps.free.iter().filter(|(o, _)| within(l, *o, class));
    inside.flat_map(|(_, vs)| vs).any(|&v| !within(l, v, outer))
}

/// Adds to class definition `td` a leading constructor parameter of `params` for each value of
/// `free` and a private field of `fields`, at the value's definition span of `spans`, for each its
/// methods use; makes the references to them in its methods and nested classes, but to those a
/// nested local class captures itself by `nested`, read the fields and elsewhere the parameters.
fn add_proxies(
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
    l.captured_params.extend(free.values.iter().zip(params).map(|(&v, &p)| ((class, v), p)));
    let mut field_defs = Vec::new();
    for ((&v, &field), &at) in free.in_methods.iter().zip(fields).zip(spans) {
        l.fields.insert(field, field);
        l.captured_fields.insert((class, v), field);
        let info = l.u.info(v);
        let tpt = l.type_tree(info, Span::NONE);
        field_defs.push(l.build().val_def(field, tpt, None, at));
        let i = free.values.iter().position(|&w| w == v).expect("a free value");
        l.proxies.push((field, params[i]));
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
            _ => redirect(l, stat, &free.values, params, None),
        }
        super::nested_reads::redirect(l, stat, class, (&free.in_methods, fields), nested)?;
    }
    let stats: Vec<TNodeId> = field_defs.into_iter().chain(l.tpd.items(body).iter().copied()).collect();
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    Ok(())
}

/// Places the leading constructor parameters of class definition `td` at `spans`, the
/// definitions of the values they stand for, as dotty's proxies take their coordinates on
/// Scala.js.
fn at_definitions(l: &mut Lower, td: TNodeId, spans: &[Span]) {
    let Some(template) = l.tpd.class_template(td) else { return };
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(template.constr) else { return };
    let Some(&first) = l.tpd.clause_items(paramss).first() else { return };
    for (p, &span) in l.tpd.items(first).to_vec().into_iter().zip(spans) {
        l.tpd.get_mut(p).span = span;
    }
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
