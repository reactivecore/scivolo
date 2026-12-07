// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! The secondary constructors of a lifted local class: each takes the local values free in it as
//! its own leading parameters and passes them on in its self-constructor call (dotty's
//! `addFreeParams` and `addFreeArgs` for constructors).

use super::class_proxies::redirect;
use super::dependencies::Dependencies;
use super::lift_names::{Pending, Proxy};
use super::local_lift::Captured;
use super::local_proxies::proxy;
use super::walk::without_type_args;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Template, Tree};

/// A secondary constructor of a local class: its definition, its symbol, the values free in it
/// in `Dependencies` order and their parameters.
pub struct Secondary {
    pub def: TNodeId,
    pub ctor: SymbolId,
    pub values: Vec<SymbolId>,
    pub params: Vec<SymbolId>,
}

/// Finds the secondary constructors of class definition `td` with the values `deps` finds free in
/// each, those `keep` accepts.
pub fn secondaries(
    l: &Lower,
    td: TNodeId,
    deps: &Dependencies,
    keep: impl Fn(SymbolId) -> bool,
) -> Vec<Secondary> {
    let Template { constr, body, .. } = l.tpd.class_template(td).expect("a class definition");
    let primary = l.tpd.sym(constr);
    let mut out = Vec::new();
    for &def in l.tpd.items(body) {
        if !matches!(l.tpd.tree(def), Tree::DefDef { .. }) {
            continue;
        }
        let Some(ctor) = l.tpd.sym(def).filter(|&s| l.u.is_constructor(s) && Some(s) != primary) else {
            continue;
        };
        let values: Vec<SymbolId> = deps.of(ctor).iter().copied().filter(|&v| keep(v)).collect();
        out.push(Secondary { def, ctor, values, params: Vec::new() });
    }
    out
}

/// Makes the parameters of each of `secondaries`, put in `pending` to name.
pub fn make_params(l: &mut Lower, secondaries: &mut [Secondary], pending: &mut Pending) {
    for s in secondaries {
        s.params = s.values.iter().map(|&v| proxy(l, v, s.ctor, Kind::Param, Flags::default())).collect();
        let captured = s.values.iter().map(|&value| Captured { holder: s.ctor, value });
        l.lifted.secondary_params.extend(captured.zip(s.params.iter().copied()));
        let proxies =
            s.values.iter().zip(&s.params).map(|(&value, &sym)| Proxy { owner: s.ctor, value, sym });
        pending.proxies.extend(proxies);
    }
}

/// Puts the parameters of each of `secondaries` of `class` first, at `spans` of its values on
/// Scala.js, makes the references to the values in its body read them, and passes the values of
/// the constructor its self-constructor call calls, `primary`'s values or another secondary's.
pub fn add_params(
    l: &mut Lower,
    class: SymbolId,
    secondaries: &[Secondary],
    primary: (SymbolId, &[SymbolId]),
    spans: impl Fn(&mut Lower, SymbolId) -> Span,
) -> Result<()> {
    for s in secondaries.iter().filter(|s| !s.values.is_empty()) {
        super::leading_params::add_params(l, s.def, s.ctor, &s.params);
        if l.backend == crate::Backend::Js {
            let at: Vec<Span> = s.values.iter().map(|&v| spans(l, v)).collect();
            super::leading_params::place_params(l, s.def, &at);
        }
        redirect(l, s.def, &s.values, &s.params, None);
    }
    for s in secondaries {
        for t in super::explicit_outer::terms(l, s.def, false) {
            let Some(callee) = self_call(l, t, class) else { continue };
            let values = match secondaries.iter().find(|o| o.ctor == callee) {
                Some(o) => &o.values[..],
                None if callee == primary.0 => primary.1,
                None => continue,
            };
            pass(l, t, values, s)?;
        }
    }
    Ok(())
}

/// Makes the references in the secondary constructors of class definition `td` to the primary
/// constructor's enclosing instance or captured values, which lifting and hoisting put there,
/// read the secondary constructor's own parameter for it; fails where it has none.
pub fn own_params(l: &mut Lower, td: TNodeId) -> Result<()> {
    let Some(Template { constr, body, .. }) = l.tpd.class_template(td) else { return Ok(()) };
    let (Some(class), Some(primary)) = (l.tpd.sym(td), l.tpd.sym(constr)) else { return Ok(()) };
    for def in l.tpd.items(body).to_vec() {
        let Some(ctor) = l.tpd.sym(def).filter(|&s| l.u.is_constructor(s) && s != primary) else { continue };
        if !matches!(l.tpd.tree(def), Tree::DefDef { .. }) {
            continue;
        }
        for t in super::explicit_outer::terms(l, def, false) {
            let Some(p) = l.tpd.sym(t).filter(|_| matches!(l.tpd.tree(t), Tree::Ident { .. })) else {
                continue;
            };
            if l.u.symbol(p).owner != Some(primary) || l.u.symbol(p).kind != Kind::Param {
                continue;
            }
            let own = match l.u.symbol(p).name == names::nme::OUTER {
                true => super::outer_ctors::param(l, def),
                false => {
                    let value = l.lifted.captured_params.iter().find(|&(c, &q)| c.holder == class && q == p);
                    let own = |(c, _): (&Captured, _)| Captured { holder: ctor, value: c.value };
                    value.and_then(|v| l.lifted.secondary_params.get(&own(v)).copied())
                }
            };
            let Some(own) = own else {
                return unsupported(
                    l.tpd.span(t),
                    "a secondary constructor reading a value it does not take",
                );
            };
            let node = l.ident(own, l.tpd.span(t));
            l.copy_node(t, node);
        }
    }
    Ok(())
}

/// The constructor of `class` that `t` calls on `this`, if it is such a call.
fn self_call(l: &Lower, t: TNodeId, class: SymbolId) -> Option<SymbolId> {
    let Tree::Apply { fun, .. } = *l.tpd.tree(t) else { return None };
    let callee = without_type_args(l.tpd, fun);
    let Tree::Select { qualifier, .. } = *l.tpd.tree(callee) else { return None };
    let on_this = matches!(l.tpd.tree(qualifier), Tree::This { .. }) && l.tpd.sym(qualifier) == Some(class);
    l.tpd.sym(callee).filter(|&c| on_this && l.u.is_constructor(c) && l.u.symbol(c).owner == Some(class))
}

/// Passes `values` first in call `t` in secondary constructor `s`, each as the parameter of `s`
/// standing for it.
fn pass(l: &mut Lower, t: TNodeId, values: &[SymbolId], s: &Secondary) -> Result<()> {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return Ok(()) };
    let at = l.tpd.span(fun).end_pos();
    let mut all = Vec::new();
    for v in values {
        let Some(i) = s.values.iter().position(|w| w == v) else {
            return unsupported(
                l.tpd.span(t),
                "a self-constructor call passing a value its constructor lacks",
            );
        };
        all.push(l.ident(s.params[i], at));
    }
    all.extend(l.tpd.items(args).iter().copied());
    let args = l.tpd.list(&all);
    l.tpd.get_mut(t).tree = Tree::Apply { fun, args };
    Ok(())
}
