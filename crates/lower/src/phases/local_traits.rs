// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! The methods and constructors of local traits (dotty's `LambdaLift` for traits): each using
//! local values of the enclosing methods takes them first, as parameters; its calls pass them.

use super::dependencies::Dependencies;
use super::leading_params::add_params;
use super::lift_names::{Pending, Proxy, fresh};
use super::lifted::substitute;
use super::lifted_calls::make_call;
use super::local_free::is_method;
use super::local_lift::{Captured, TraitMethod, ValueParam};
use super::local_proxies::proxy;
use super::trait_overrides::on_super;
use super::walk::subtrees;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::tags::{FINAL, LAZY};
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Template, Tree};

/// Gives each method of local trait definitions `traits` that uses local values by `deps`
/// leading parameters standing for them, put in `pending` to name, and makes its calls in unit
/// `root` pass the values. A private one gets a fresh name `m$N`. A lazy value, object or
/// non-private method using some keeps its accessor or method, deferred, its parameters and
/// right-hand side moved into a method taking them (`trait_lazies::split`), which only `super`
/// calls call directly.
pub fn transform(
    l: &mut Lower,
    root: TNodeId,
    traits: &[TNodeId],
    deps: &Dependencies,
    pending: &mut Pending,
) -> Result<()> {
    let mut defs = Vec::new();
    for &td in traits {
        let Template { body, .. } = l.tpd.class_template(td).expect("a trait definition");
        for stat in l.tpd.items(body).to_vec() {
            let sym = l.tpd.sym(stat);
            let method = sym
                .filter(|&s| matches!(l.tpd.tree(stat), Tree::DefDef { .. }) && is_method(l, Some(s)))
                .filter(|&m| !deps.of(m).is_empty());
            defs.extend(method.map(|m| (td, stat, m)));
        }
    }
    let (split, plain): (Vec<_>, Vec<_>) =
        defs.iter().copied().partition(|&(.., m)| has(l.u, m, LAZY) || l.lifted.trait_split.contains(&m));
    let mut methods: FxHashMap<SymbolId, Callee> =
        plain.iter().map(|&(.., m)| (m, Callee { sym: m, values: deps.of(m), super_only: false })).collect();
    let mut bodies: FxHashMap<SymbolId, (TNodeId, SymbolId)> = FxHashMap::default();
    for (td, stat, member) in split {
        let (def, body) = super::trait_lazies::split(l, td, stat, member);
        bodies.insert(member, (def, body));
        let super_only = !has(l.u, member, FINAL);
        methods.insert(member, Callee { sym: body, values: deps.of(member), super_only });
    }
    pass_values(l, root, &methods)?;

    for (td, def, member) in defs {
        let values = deps.of(member);
        let (def, m) = bodies.get(&member).copied().unwrap_or((def, member));
        if m == member {
            let trait_ = l.tpd.sym(td).expect("a trait's symbol");
            let name = fresh(l, trait_, &l.u.symbol(m).name.clone());
            l.u.rename(m, &name);
        }
        let params: Vec<SymbolId> =
            values.iter().map(|&v| proxy(l, v, m, Kind::Param, Flags::default())).collect();
        let pairs = values.iter().zip(&params);
        pending.proxies.extend(pairs.map(|(&value, &sym)| Proxy { owner: member, value, sym }));
        let info = l.u.info(m);
        add_params(l, def, m, &params);
        if let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(def) {
            substitute(l, rhs, &values.iter().copied().zip(params.iter().copied()).collect());
        }
        l.lifted.trait_methods.insert(m, TraitMethod::new(info, values, &params));
    }
    Ok(())
}

/// A method of a local trait that calls pass values to: the method they call instead, the values,
/// and whether only `super` calls call it.
struct Callee<'a> {
    sym: SymbolId,
    values: &'a [SymbolId],
    super_only: bool,
}

/// Gives the constructor of local trait definition `td` leading parameters `params` standing
/// for `values` in its parents and initializing statements, recorded as for its methods.
pub fn init_params(l: &mut Lower, td: TNodeId, values: &[SymbolId], params: &[SymbolId]) {
    let Template { constr, parents, body, .. } = l.tpd.class_template(td).expect("a trait definition");
    let ctor = l.tpd.sym(constr).expect("a constructor's symbol");
    let info = l.u.info(ctor);
    add_params(l, constr, ctor, params);
    let stats = l.tpd.items(parents).iter().chain(l.tpd.items(body)).copied().collect::<Vec<_>>();
    for stat in stats {
        let member = match l.tpd.tree(stat) {
            Tree::DefDef { .. } => is_method(l, l.tpd.sym(stat)),
            Tree::TypeDef { .. } => true,
            _ => false,
        };
        if !member {
            super::class_proxies::redirect(l, stat, values, params, None);
        }
    }
    l.lifted.trait_methods.insert(ctor, TraitMethod::new(info, values, params));
}

/// Makes the arguments at `at` by which a method of `class` passes trait method `meth` the local
/// values it takes: the fields of `class` holding them.
pub fn field_args(l: &mut Lower, class: SymbolId, meth: SymbolId, at: Span) -> Result<Vec<TNodeId>> {
    let values = l.lifted.trait_methods.get(&meth).map(|m| m.params.clone()).unwrap_or_default();
    let mut args = Vec::new();
    for ValueParam { value, .. } in values {
        let Some(&field) = l.lifted.captured_fields.get(&Captured { holder: class, value }) else {
            return unsupported(at, "classes mixing in local traits other than local classes");
        };
        let this = l.this(class, at);
        args.push(l.select(this, field, at));
    }
    Ok(args)
}

/// The arguments of the call in `class` of trait constructor `init` at `at`: the constructor
/// parameters of `class` standing for the local values `init` takes.
pub fn init_args(l: &mut Lower, class: SymbolId, init: SymbolId, at: Span) -> Result<Vec<TNodeId>> {
    let values = l.lifted.trait_methods.get(&init).map(|m| m.params.clone()).unwrap_or_default();
    let mut args = Vec::new();
    for ValueParam { value, .. } in values {
        let Some(&p) = l.lifted.captured_params.get(&Captured { holder: class, value }) else {
            return unsupported(at, "classes mixing in local traits other than local classes");
        };
        args.push(l.ident(p, at));
    }
    Ok(args)
}

/// Makes the calls in `root` of the keys of `methods`, and the references to them outside
/// calls, call the method of their callee and pass its values first; of a callee called only by
/// `super` calls, those calls.
fn pass_values(l: &mut Lower, root: TNodeId, methods: &FxHashMap<SymbolId, Callee>) -> Result<()> {
    let trees = subtrees(l.tpd, root);
    let funs: FxHashSet<TNodeId> = trees
        .iter()
        .filter_map(|&t| match *l.tpd.tree(t) {
            Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } => Some(fun),
            _ => None,
        })
        .collect();
    for t in trees {
        let (reference, args) = match *l.tpd.tree(t) {
            Tree::Apply { fun, args } => (fun, l.tpd.items(args).to_vec()),
            Tree::TypeApply { fun, .. }
                if !funs.contains(&t) && l.tpd.sym(fun).is_some_and(|m| methods.contains_key(&m)) =>
            {
                return unsupported(l.tpd.span(t), "references to generic methods of local traits");
            }
            Tree::Select { .. } | Tree::Ident { .. } if !funs.contains(&t) => (t, Vec::new()),
            _ => continue,
        };
        let target = super::walk::without_type_args(l.tpd, reference);
        let called = l
            .tpd
            .sym(target)
            .filter(|_| matches!(l.tpd.tree(target), Tree::Select { .. } | Tree::Ident { .. }));
        let Some((member, callee)) = called.and_then(|m| methods.get(&m).map(|c| (m, c))) else { continue };
        if callee.super_only && !on_super(l, target) {
            continue;
        }
        let (m, values) = (callee.sym, callee.values);
        if let Tree::Select { qualifier: qual, .. } = *l.tpd.tree(target)
            && m != member
        {
            let select = l.select(qual, m, l.tpd.span(target));
            let tree = l.tpd.tree(select).clone();
            (l.tpd.get_mut(target).tree, l.tpd.get_mut(target).sym) = (tree, Some(m));
        }
        let span = l.tpd.span(reference);
        let fun = match reference == t {
            true => {
                let n = l.tpd.get(t);
                let (tree, span, tpe, sym) = (n.tree.clone(), n.span, n.tpe, n.sym);
                l.tpd.node(tree, span, tpe, sym)
            }
            false => reference,
        };
        let mut all: Vec<TNodeId> = values.iter().map(|&v| l.ident(v, span.end_pos())).collect();
        all.extend(args);
        make_call(l, t, m, reference, fun, all);
    }
    Ok(())
}
