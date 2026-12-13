// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! Lambdas and local methods (dotty's `LambdaLift`): each `{ def $anonfun(ps) = body; closure }`
//! and each `def f(ps) = body` in a block of a class's methods, field initializers or statements
//! becomes a private method taking the captured values first, of the enclosing class it is
//! narrowed into, of the class if it needs `this`, else static in the top-level class; closures
//! and calls pass them.

use super::captures::{Lifted, dependencies};
use super::lift_names::{Named, Pending, name_all};
use super::lift_order::{append_in_order, class_path, class_stats, function_seq, in_constructor, stat_key};
use super::lifted::{Method, lift, methods, post_order};
use super::proxy_names::name_late;
use super::walk::children;
use crate::symbols::{has, is_static};
use crate::{Lower, Result, unsupported};
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::tags::STATIC;
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// A function to lift: its definition, the block it is in, its closure if a lambda, the function
/// it is in, the values it captures, whether it needs `this`, the enclosing class it is lifted
/// into instead, whether it is in the constructor (a field initializer or statement), whether it
/// loads the module of the object of the `@static` method it is in (`static_lifts::module_loads`).
pub struct Function {
    pub def: TNodeId,
    pub block: TNodeId,
    pub closure: Option<TNodeId>,
    pub sym: SymbolId,
    pub parent: Option<usize>,
    pub captured: Vec<SymbolId>,
    pub this: bool,
    pub into: Option<SymbolId>,
    pub ctor: bool,
    pub module: bool,
}

impl Function {
    /// Whether its method is an instance method: one using `this` or narrowed into a class, and
    /// on Scala.js every one but those in static methods, whose enclosing class dotty skips
    /// (dotty's `liftLocals`, `enclosingClass`).
    pub fn instance(&self, l: &mut Lower) -> bool {
        if self.this || self.into.is_some() {
            return true;
        }
        let owners = std::iter::successors(l.u.symbol(self.sym).owner, |&o| l.u.symbol(o).owner);
        let terms: Vec<SymbolId> = owners.take_while(|&o| !l.u.is_class(o)).collect();
        let in_static = terms.into_iter().any(|o| has(l.u, o, STATIC));
        l.backend == crate::Backend::Js && !in_static
    }

    /// Whether this is a lambda's method, kept as a closure or not (dotty's `isAnonymousFunction`).
    pub fn is_anonymous(&self, l: &Lower) -> bool {
        self.closure.is_some() || l.u.symbol(self.sym).name == nme::ANON_FUN
    }
}

/// The functions of a class to lift and their methods.
struct Lifting {
    td: TNodeId,
    class: SymbolId,
    functions: Vec<Function>,
    methods: Vec<Method>,
    /// The index among the class's statements of the one each function is in.
    stat_of: Vec<usize>,
}

/// Lifts the lambdas and local methods of class definitions `classes` into methods of their
/// classes, naming them with the proxies and local classes of `pending`; the proxies are named
/// first, those found by dotty's `computeFreeVars` and of `$adapted` methods last.
/// `in_match_values` are the functions in the values `PatternMatcher` bound.
pub fn transform(
    l: &mut Lower,
    classes: &[TNodeId],
    mut pending: Pending,
    in_match_values: &FxHashSet<SymbolId>,
) -> Result<()> {
    let (mut liftings, mut lifted_before) = (Vec::<Lifting>::new(), FxHashMap::default());
    for &td in classes {
        let Some(c) = prepare(l, td, &pending, &lifted_before)? else { continue };
        for f in &c.functions {
            let home = f.instance(l).then(|| super::narrowed::home(l, c.class, f));
            if !f.captured.is_empty() || home.is_some() {
                lifted_before.insert(f.sym, Lifted { captured: f.captured.clone(), home });
            }
        }
        liftings.push(c);
    }
    let named: Vec<Named> = liftings
        .iter()
        .map(|c| Named { td: c.td, class: c.class, functions: &c.functions, methods: &c.methods })
        .collect();
    name_all(l, classes, &named, &mut pending)?;
    let lifted: Vec<_> = liftings.iter().map(|c| (c.class, &c.functions[..], &c.methods[..])).collect();
    let callers: Vec<SymbolId> = pending.callers.iter().map(|c| c.class).collect();
    for caller in &pending.callers {
        super::class_calls::calls_from_class(l, caller, &callers, &lifted)?;
    }
    let spans = liftings
        .iter()
        .map(|c| (c.td, c.stat_of.iter().zip(&c.functions).map(|(&s, f)| (s, l.tpd.span(f.def))).collect()))
        .collect();
    let (mut deferred, mut placed) = (Vec::new(), Vec::new());
    for c in liftings {
        let (lifted, adapted) = lift(l, (c.td, c.class), &c.functions, &c.methods, in_match_values)?;
        deferred.extend(adapted);
        let path = class_path(l, c.td, classes, &spans);
        let order = post_order(&c.functions);
        let (mut stat, mut in_ctor, mut seq) = (0, false, 0);
        for def in lifted {
            let sym = l.tpd.sym(def);
            let owner = sym.and_then(|s| l.u.symbol(s).owner);
            let Some(&td) = classes.iter().find(|&&td| l.tpd.sym(td) == owner) else {
                return unsupported(l.tpd.span(def), "lifting into a class of another unit");
            };
            if let Some(i) = c.methods.iter().position(|m| Some(m.sym) == sym) {
                (stat, in_ctor) = (c.stat_of[i], c.functions[i].ctor);
                seq = function_seq(order.iter().position(|&j| j == i).unwrap_or(0));
            }
            placed.push((td, [&path[..], &stat_key(in_ctor, stat, seq)].concat(), def));
        }
    }
    append_in_order(l, placed);
    name_late(l, &mut pending, &deferred);
    Ok(())
}

/// The functions of class definition `td` with their dependencies and methods, if any.
fn prepare(
    l: &mut Lower,
    td: TNodeId,
    pending: &Pending,
    lifted_before: &FxHashMap<SymbolId, Lifted>,
) -> Result<Option<Lifting>> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { parents, .. } = *l.tpd.tree(template) else { return Ok(None) };
    let mut in_args = Vec::new();
    for a in super::trait_params::trait_args(l, parents) {
        collect(l, a, None, &mut in_args);
    }
    if !in_args.is_empty() && l.lifted.local_classes.contains_key(&class) {
        return unsupported(l.tpd.span(td), "lambdas in trait arguments of local classes");
    }
    let stats = class_stats(l, td);
    let (mut functions, mut roots, mut in_static) = (Vec::new(), Vec::new(), Vec::new());
    let mut stat_of = Vec::new();
    for (i, &stat) in stats.iter().enumerate() {
        let in_ctor = in_constructor(l, stat);
        let first = functions.len();
        if l.tpd.sym(stat).is_some_and(|s| has(l.u, s, STATIC)) {
            in_static.push(first);
        }
        let root = match *l.tpd.tree(stat) {
            Tree::DefDef { rhs: Some(rhs), .. } => rhs,
            Tree::DefDef { .. } | Tree::TypeDef { .. } => continue,
            _ => stat,
        };
        roots.push(root);
        collect(l, root, None, &mut functions);
        stat_of.resize(functions.len(), i);
        if in_static.last() == Some(&first) {
            in_static.extend(first + 1..functions.len());
        }
        if in_ctor {
            for f in &mut functions[first..] {
                f.ctor = true;
            }
        }
    }
    if functions.is_empty() {
        return Ok(None);
    }
    let owner = l.u.symbol(class).owner.expect("a class's owner");
    let in_class = is_static(l.u, class)
        && super::narrowed::statically_nested(l, class)
        && (l.u.is_module_class(class) || l.u.symbol(owner).kind != Kind::Package);
    for f in &mut functions {
        f.this = (!f.is_anonymous(l) || f.ctor) && in_class;
    }
    super::narrowed::narrow(l, class, &mut functions);
    dependencies(l, &mut functions, class, &roots, (in_class, pending), lifted_before)?;
    for (i, f) in functions.iter_mut().enumerate() {
        f.this &= !in_static.contains(&i);
    }
    super::static_lifts::module_loads(l, &mut functions);
    super::narrowed::check(l, class, &mut functions)?;
    let methods = methods(l, class, &functions)?;
    Ok(Some(Lifting { td, class, functions, methods, stat_of }))
}

/// The lambdas and local methods under `t` in pre-order, `parent` the one they are in.
fn collect(l: &Lower, t: TNodeId, parent: Option<usize>, out: &mut Vec<Function>) {
    if let Some((def, closure, sym)) = lambda(l, t) {
        out.push(Function {
            def,
            block: t,
            closure: Some(closure),
            sym,
            parent,
            captured: Vec::new(),
            this: false,
            into: None,
            ctor: false,
            module: false,
        });
        let index = out.len() - 1;
        if let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(def) {
            collect(l, rhs, Some(index), out);
        }
        return;
    }
    match *l.tpd.tree(t) {
        Tree::TypeDef { .. } => {}
        Tree::Block { stats, expr } => {
            for &s in l.tpd.items(stats) {
                match (l.tpd.tree(s), l.tpd.sym(s)) {
                    (Tree::DefDef { rhs: Some(rhs), .. }, Some(sym)) => {
                        let rhs = *rhs;
                        out.push(Function {
                            def: s,
                            block: t,
                            closure: None,
                            sym,
                            parent,
                            captured: Vec::new(),
                            this: false,
                            into: None,
                            ctor: false,
                            module: false,
                        });
                        let index = out.len() - 1;
                        collect(l, rhs, Some(index), out);
                    }
                    _ => collect(l, s, parent, out),
                }
            }
            collect(l, expr, parent, out);
        }
        _ => {
            for c in children(l.tpd, t) {
                collect(l, c, parent, out);
            }
        }
    }
}

/// The `$anonfun` definition, closure and method symbol of lambda block `t`.
pub fn lambda(l: &Lower, t: TNodeId) -> Option<(TNodeId, TNodeId, SymbolId)> {
    let Tree::Block { stats, expr } = *l.tpd.tree(t) else { return None };
    let &[def] = l.tpd.items(stats) else { return None };
    let Tree::Closure { meth, .. } = *l.tpd.tree(expr) else { return None };
    let sym = l.tpd.sym(def)?;
    (matches!(l.tpd.tree(def), Tree::DefDef { .. }) && l.tpd.sym(meth) == Some(sym))
        .then_some((def, expr, sym))
}
