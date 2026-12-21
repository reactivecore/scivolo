// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala

use super::lambda_lift::Function;
use super::lift_names::Caller;
use super::lifted::Method;
use super::lifted_calls::{call_of, push_terms_in, redirect};
use super::local_free::{is_method, original_owner, within};
use super::local_lift::Captured;
use super::walk::{children, is_class_def};
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// Makes the calls of local methods defined outside them in lifted local class `caller` and the
/// classes nested in it but `callers` call their lifted methods, each of `lifted`'s class with its
/// functions and methods, passing a local trait method's parameters standing for the values, else
/// the class's fields in its methods and its constructor's parameters elsewhere, else the fields
/// of an enclosing local class (dotty's `proxyRef`). A function lifted into another of the unit's
/// classes `all` reaches the lifted method from there.
pub fn calls_from_class(
    l: &mut Lower,
    all: &[TNodeId],
    caller: &Caller,
    callers: &[SymbolId],
    lifted: &[(SymbolId, &[Function], &[Method])],
) -> Result<()> {
    let mut classes = vec![(caller.td, caller.class)];
    while let Some((td, class)) = classes.pop() {
        let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
        let functions = lifted.iter().find(|e| e.0 == class).map_or(&[][..], |e| e.1);
        for stat in children(l.tpd, template) {
            let own = l.tpd.sym(stat).and_then(|m| l.lifted.trait_methods.get(&m)).map(|m| m.params.clone());
            let ctor = l.tpd.sym(stat).filter(|&s| l.u.is_constructor(s) && class == caller.class);
            let mut todo = vec![(stat, false, false, None)];
            while let Some((t, in_method, in_function, into)) = todo.pop() {
                let in_method = in_method || defines_method(l, t);
                let own_function = functions.iter().find(|f| f.def == t);
                let in_function = in_function || own_function.is_some_and(|f| f.ctor);
                let into = own_function.map_or(into, |f| f.into);
                if matches!(l.tpd.tree(t), Tree::TypeDef { .. }) {
                    let nested = l.tpd.sym(t).filter(|c| is_class_def(l.tpd, t) && !callers.contains(c));
                    classes.extend(nested.map(|c| (t, c)));
                    continue;
                }
                let found = lifted.iter().find_map(|&(c, fs, ms)| {
                    call_of(l, t, fs).map(|(i, reference, args)| (c, &fs[i], &ms[i], reference, args))
                });
                let found = found.filter(|&(_, f, ..)| !within(l, f.sym, class));
                let Some((home, f, method, reference, args)) = found else {
                    let mut terms = Vec::new();
                    push_terms_in(l, t, &mut terms);
                    todo.extend(terms.into_iter().map(|c| (c, in_method, in_function, into)));
                    continue;
                };
                let span = l.tpd.span(reference);
                let home = l.u.symbol(method.sym).owner.unwrap_or(home);
                let around = into.filter(|&c| c != class);
                let around = around.and_then(|c| Some((*all.iter().find(|&&t| l.tpd.sym(t) == Some(c))?, c)));
                let (from, in_from) = around.map_or(((td, class), in_method), |a| (a, true));
                let receiver = match f.instance(l) && !l.u.is_static_module(home) && into != Some(home) {
                    true => super::outer_fields::outer_path(l, from, home, in_from, span)?,
                    false => l.this(home, span),
                };
                let values: Vec<SymbolId> = f.captured.iter().map(|&v| captured_value(l, v)).collect();
                let has_param = |v: &SymbolId| caller.params.iter().any(|(w, _)| w == v);
                let in_function = in_function && values.iter().all(has_param);
                let mut captured = Vec::new();
                for v in values {
                    let proxy = match &own {
                        Some(pairs) => pairs.iter().find(|p| p.value == v).map(|p| l.ident(p.param, span)),
                        None if class != caller.class => None,
                        None if let Some(&p) = ctor.and_then(|c| {
                            l.lifted.secondary_params.get(&Captured { holder: c, value: v })
                        }) && !in_method =>
                        {
                            Some(l.ident(p, span.end_pos()))
                        }
                        None if in_function => own_proxy(l, caller, v, false, span),
                        None => own_proxy(l, caller, v, in_method, span),
                    };
                    let proxy = match proxy {
                        Some(p) => p,
                        None => enclosing_proxy(l, (td, class), v, in_method, span)?,
                    };
                    captured.push(proxy);
                }
                redirect(l, t, (receiver, f, method), reference, captured, args);
                todo.extend(children(l.tpd, t).into_iter().map(|c| (c, in_method, in_function, into)));
            }
        }
    }
    Ok(())
}

/// Whether `t` defines a method whose body runs outside the constructor: a member's or that of a
/// lambda in the constructor.
fn defines_method(l: &Lower, t: TNodeId) -> bool {
    matches!(l.tpd.tree(t), Tree::DefDef { .. }) && is_method(l, l.tpd.sym(t))
}

/// Determines the value that `v` stands for: `v` itself, unless it is the parameter by which the
/// constructor of a lifted local class or a method of a local trait takes a value it captures.
pub fn captured_value(l: &Lower, mut v: SymbolId) -> SymbolId {
    while let Some(value) = passed_value(l, v) {
        v = value;
    }
    v
}

/// The captured value that parameter `param` directly stands for, if any.
fn passed_value(l: &Lower, param: SymbolId) -> Option<SymbolId> {
    let tables = [&l.lifted.captured_params, &l.lifted.secondary_params];
    let in_class = tables.into_iter().flatten().find(|&(_, &p)| p == param).map(|(c, _)| c.value);
    in_class.or_else(|| {
        let params = l.lifted.trait_methods.values().flat_map(|m| &m.params);
        params.into_iter().find(|p| p.param == param).map(|p| p.value)
    })
}

/// The field of local class `caller` for value `v` read in a method, else its constructor's
/// parameter, if it has one.
fn own_proxy(l: &mut Lower, caller: &Caller, v: SymbolId, in_method: bool, span: Span) -> Option<TNodeId> {
    let proxies = if in_method { &caller.fields } else { &caller.params };
    let &(_, p) = proxies.iter().find(|&&(w, _)| w == v)?;
    Some(match in_method {
        true => {
            let at = span.end_pos();
            let this = l.this(caller.class, at);
            l.select(this, p, at)
        }
        false => l.ident(p, span),
    })
}

/// The field for value `v` of the innermost local class enclosing `class` that keeps one, read
/// through the enclosing instances.
fn enclosing_proxy(
    l: &mut Lower,
    (td, class): (TNodeId, SymbolId),
    v: SymbolId,
    in_method: bool,
    span: Span,
) -> Result<TNodeId> {
    let at = if in_method { span.end_pos() } else { span };
    let mut outer = original_owner(l, class);
    while let Some(c) = outer {
        if let Some(&field) = l.lifted.captured_fields.get(&Captured { holder: c, value: v }) {
            let path = super::outer_fields::outer_path(l, (td, class), c, in_method, at)?;
            return Ok(l.select(path, field, at));
        }
        outer = original_owner(l, c);
    }
    unsupported(span, "local classes calling local methods through other methods")
}
