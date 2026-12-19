// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Mixin.scala
//! Trait parameters in dotty's `Mixin`: a trait's constructor `$init$` takes none, and a class's
//! call of a trait's constructor becomes the arguments that initialize the trait's parameter
//! accessors (`transformConstructor`).

use super::trait_fields::{forwarder, implemented_by};
use crate::{Lower, Result, unsupported};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{List, TNodeId, Tree};

/// A class's call of a trait's constructor.
pub struct TraitCall {
    pub span: Span,
    /// The definitions of arguments evaluated in another order than the parameters'.
    pub prefix: Vec<TNodeId>,
    pub args: Vec<TNodeId>,
}

/// Makes trait constructor definition `constr` take no parameters but those standing for the
/// local values it uses, if it takes others.
pub fn strip_params(l: &mut Lower, constr: TNodeId) {
    let Tree::DefDef { name, paramss, tpt, rhs } = *l.tpd.tree(constr) else { unreachable!("a constructor") };
    let ctor = l.tpd.sym(constr).expect("a constructor's symbol");
    let lifted: Vec<SymbolId> = l
        .lifted
        .trait_methods
        .get(&ctor)
        .map(|m| m.params.iter().map(|p| p.param).collect())
        .unwrap_or_default();
    let clauses = l.tpd.clause_items(paramss).to_vec();
    let all: Vec<TNodeId> = clauses.iter().flat_map(|&c| l.tpd.items(c)).copied().collect();
    let values = all.iter().filter(|&&p| !matches!(l.tpd.tree(p), Tree::TypeDef { .. })).count();
    if values == lifted.len() {
        return;
    }
    let kept: Vec<TNodeId> =
        all.into_iter().filter(|&p| l.tpd.sym(p).is_some_and(|s| lifted.contains(&s))).collect();
    let kept = l.tpd.list(&kept);
    let paramss = l.tpd.clauses(&[kept]);
    l.tpd.get_mut(constr).tree = Tree::DefDef { name, paramss, tpt, rhs };
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let binder = l.u.fresh_binder();
    let params: Vec<_> = lifted.iter().map(|&p| (l.u.interned_name(p), l.u.info(p))).collect();
    let info = l.u.intern_method(binder, &params, unit, false, false);
    l.u.set_lowered_info(ctor, info);
}

/// Parents `parents` of a class with each call of a trait's constructor a type, and those calls
/// by trait, the values of their prefixes owned by constructor `ctor` of the class (dotty's
/// `transformConstructor`).
pub fn split_parents(l: &mut Lower, parents: List, ctor: SymbolId) -> (List, FxHashMap<SymbolId, TraitCall>) {
    let mut args = FxHashMap::default();
    let mut out = Vec::new();
    for p in l.tpd.items(parents).to_vec() {
        let Some((owner, call)) = trait_call(l, p) else {
            out.push(p);
            continue;
        };
        for &stat in &call.prefix {
            if let Some(value) = l.tpd.sym(stat) {
                l.u.set_owner(value, ctor);
            }
        }
        let tpe = l.tpd.tpe(p);
        out.push(l.type_tree(tpe, call.span));
        args.insert(owner, call);
    }
    (l.tpd.list(&out), args)
}

/// What class `class` gets for parameter accessor `getter` of a trait it mixes in, given
/// argument `arg`: a getter returning `arg` if `getter` is the member of `class`, else `arg`
/// to evaluate (dotty's `traitInits`).
pub fn param_init(
    l: &mut Lower,
    class: SymbolId,
    getter: SymbolId,
    arg: Option<TNodeId>,
    span: Span,
) -> Result<TNodeId> {
    let Some(arg) = arg else { return unsupported(span, "a parameterized trait without arguments") };
    if !implemented_by(l, class, getter) {
        return Ok(arg);
    }
    let def = forwarder(l, class, getter, Some(arg));
    let at = l.tpd.span(arg);
    l.tpd.get_mut(def).span = if at.exists() { Span::at(at.start()) } else { at };
    Ok(def)
}

/// The arguments of the calls of traits' constructors among `parents`, a call with a prefix as a
/// whole.
pub fn trait_args(l: &Lower, parents: List) -> Vec<TNodeId> {
    let args = |&p: &TNodeId| {
        let (_, call) = trait_call(l, p)?;
        Some(if call.prefix.is_empty() { call.args } else { vec![p] })
    };
    l.tpd.items(parents).iter().filter_map(args).flatten().collect()
}

/// Whether `parent` calls a trait's constructor.
pub fn calls_trait(l: &Lower, parent: TNodeId) -> bool {
    trait_call(l, parent).is_some()
}

/// The trait whose constructor `parent` calls, if it does, and the call, its clauses joined.
fn trait_call(l: &Lower, parent: TNodeId) -> Option<(SymbolId, TraitCall)> {
    let mut fun = parent;
    let (mut prefix, mut args) = (Vec::new(), Vec::new());
    loop {
        match *l.tpd.tree(fun) {
            Tree::Block { stats, expr } => {
                prefix.extend_from_slice(l.tpd.items(stats));
                fun = expr;
            }
            Tree::Apply { fun: inner, args: clause } => {
                args.splice(0..0, l.tpd.items(clause).iter().copied());
                fun = inner;
            }
            Tree::TypeApply { fun: inner, .. } => fun = inner,
            _ => break,
        }
    }
    let ctor = l.tpd.sym(fun).filter(|&s| l.u.is_constructor(s))?;
    let owner = l.u.symbol(ctor).owner.filter(|&o| l.u.is_trait(o))?;
    Some((owner, TraitCall { span: l.tpd.span(parent), prefix, args }))
}
