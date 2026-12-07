// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/InlineReducer.scala
//   compiler/src/scala/quoted/runtime/impl/QuoteMatcher.scala
//! Type bindings of patterns: the `@patternType` definitions of a quote pattern, and the types a
//! scrutinee's type gives the type variables of a pattern type it conforms to (dotty's GADT
//! approximation of quote pattern and inline match type binds).

use crate::constraint::{CHECKS_TOO_DEEP, Constraint};
use crate::tpd::{TNodeId, Tpd, Tree as T};
use crate::typer::Refusal;
use rustc_hash::FxHashMap;
use tasty::{ANY, NOTHING, SymbolId, Type, TypeId, TypeVars, Universe, VarId};

/// The refusal of a pattern whose bounds checks nested too deeply.
const TOO_DEEP: Refusal = Refusal::gap(CHECKS_TOO_DEEP);

/// Each of `binds` with whether it occurs in `t` only contravariantly, so is approximated from
/// above (dotty's `InlineReducer.getTypeBindsMap`).
pub fn bind_variances(u: &mut Universe, t: TypeId, binds: &[SymbolId]) -> Vec<(SymbolId, bool)> {
    let mut found: FxHashMap<SymbolId, i8> = FxHashMap::default();
    collect_variances(u, t, 1, binds, &mut found, 0);
    binds.iter().map(|&s| (s, found.get(&s) == Some(&-1))).collect()
}

fn collect_variances(
    u: &mut Universe,
    t: TypeId,
    v: i8,
    binds: &[SymbolId],
    found: &mut FxHashMap<SymbolId, i8>,
    depth: u32,
) {
    if depth > 32 {
        return;
    }
    let mut go = |u: &mut Universe, t, v| collect_variances(u, t, v, binds, found, depth + 1);
    match *u.ty(t) {
        Type::Sym(None, s) if binds.contains(&s) => {
            let entry = found.entry(s).or_insert(v);
            if *entry != v {
                *entry = 0;
            }
        }
        Type::Applied(tycon, args) => {
            let variances = match u.sym_of(tycon) {
                Some(c) => u.variances(c),
                None => Vec::new(),
            };
            for i in 0..u.types_of(args).len() {
                let a = u.types_of(args)[i];
                go(u, a, v * variances.get(i).copied().unwrap_or(0));
            }
            go(u, tycon, v);
        }
        Type::And(a, b) | Type::Or(a, b, _) => {
            go(u, a, v);
            go(u, b, v);
        }
        Type::Bounds(lo, hi) => {
            go(u, lo, -v);
            go(u, hi, v);
        }
        _ => {
            let mut parts = Vec::new();
            u.for_each_part(t, &mut |u, part| {
                if matches!(u.sym_ref(part), Some((None, s)) if binds.contains(&s)) {
                    parts.push(part);
                }
            });
            for p in parts.into_iter().filter(|&p| p != t) {
                go(u, p, 0);
            }
        }
    }
}

/// The types bindings `binds` stand for if `scrutinee` conforms to `pattern`, which refers to
/// them; `Err` if a check of the bounds nested too deeply (`CHECKS_TOO_DEEP`).
pub fn bound_types(
    u: &mut Universe,
    scrutinee: TypeId,
    pattern: TypeId,
    binds: &[(SymbolId, bool)],
) -> Result<Option<Vec<TypeId>>, Refusal> {
    let Some(mut b) = Bindings::new(u, binds, &[])? else { return Ok(None) };
    let conforms = b.conforms(u, scrutinee, pattern);
    b.exhausted()?;
    Ok(conforms.then(|| b.approximated()))
}

/// Pattern `t` without the `@patternType` type definitions that start its block, and their
/// symbols, each with whether it is `@fromAbove` (dotty's `instrumentTypeHoles`).
pub fn type_holes(u: &Universe, tpd: &mut Tpd, t: TNodeId) -> (TNodeId, Vec<(SymbolId, bool)>) {
    let annotated = |s: SymbolId, name: &str| {
        u.annotations(s).iter().any(|&c| {
            let owner = u.symbol(c).owner.map(|o| u.full_name(o));
            u.symbol(c).name == name && owner.as_deref() == Some("scala.quoted.runtime.Patterns$")
        })
    };
    match *tpd.tree(t) {
        T::Inlined { bindings, expansion, .. } if bindings.is_empty() => type_holes(u, tpd, expansion),
        T::Block { stats, expr } => {
            let stats = tpd.items(stats).to_vec();
            let holes: Vec<SymbolId> = stats
                .iter()
                .map_while(|&s| match tpd.tree(s) {
                    T::TypeDef { .. } => tpd.sym(s).filter(|&sym| annotated(sym, "patternType")),
                    _ => None,
                })
                .collect();
            if holes.is_empty() {
                return (t, Vec::new());
            }
            let (span, tpe) = (tpd.span(t), tpd.get(t).tpe);
            let rest = tpd.list(&stats[holes.len()..]);
            let block = tpd.node(T::Block { stats: rest, expr }, span, tpe, None);
            (block, holes.into_iter().map(|s| (s, annotated(s, "fromAbove"))).collect())
        }
        _ => (t, Vec::new()),
    }
}

/// A pattern's type bindings as type variables of one constraint (dotty's GADT bounds of
/// `instrumentTypeHoles`), its spliced type symbols as the types they stand for.
pub struct Bindings {
    c: Constraint,
    /// Each binding with its variable and whether it is approximated from above.
    vars: Vec<(SymbolId, VarId, bool)>,
    /// Each binding and spliced type symbol with the type it stands for.
    subst: Vec<(SymbolId, TypeId)>,
}

impl Bindings {
    /// The variables of `binds` constrained by their bounds, `spliced` replaced; `None` if the
    /// bounds contradict each other, `Err` if a check of them nested too deeply.
    pub fn new(
        u: &mut Universe,
        binds: &[(SymbolId, bool)],
        spliced: &[(SymbolId, TypeId)],
    ) -> Result<Option<Bindings>, Refusal> {
        let mut c = Constraint::default();
        let mut b = Bindings { c: Constraint::default(), vars: Vec::new(), subst: spliced.to_vec() };
        for &(s, from_above) in binds {
            let v = c.fresh(u);
            let Some(id) = u.var(v) else { unreachable!("a type variable") };
            b.vars.push((s, id, from_above));
            b.subst.push((s, v));
        }
        for &(s, id, _) in &b.vars.clone() {
            let info = u.info(s);
            if let Type::Bounds(lo, hi) | Type::Alias(lo @ hi) = *u.ty(info) {
                let (lo, hi) = (b.bound(u, lo), b.bound(u, hi));
                let ok = (lo == NOTHING || c.add_lower(u, id, lo)) && (hi == ANY || c.add_upper(u, id, hi));
                if c.take_exhausted() {
                    return Err(TOO_DEEP);
                }
                if !ok {
                    return Ok(None);
                }
            }
        }
        b.c = c;
        Ok(Some(b))
    }

    /// `Err` if a check of the bindings' bounds nested too deeply since the last call.
    pub fn exhausted(&mut self) -> Result<(), Refusal> {
        if self.c.take_exhausted() { Err(TOO_DEEP) } else { Ok(()) }
    }

    /// Pattern type `t` with the bindings' variables and the spliced types.
    pub fn bound(&self, u: &mut Universe, t: TypeId) -> TypeId {
        u.map_type(t, &mut |u, part| match u.sym_ref(part) {
            Some((None, s)) => self.subst.iter().find(|&&(x, _)| x == s).map(|&(_, t)| t),
            _ => None,
        })
    }

    /// Whether `scrutinee` conforms to pattern type `pattern`, constraining the bindings.
    pub fn conforms(&mut self, u: &mut Universe, scrutinee: TypeId, pattern: TypeId) -> bool {
        let pattern = self.bound(u, pattern);
        u.is_subtype_in(scrutinee, pattern, &mut self.c)
    }

    /// The type of each binding: its lower bound, its upper one if approximated from above,
    /// unless instantiated (dotty's `typeHoleApproximation`).
    pub fn approximated(&self) -> Vec<TypeId> {
        let approximated = self.vars.iter().map(|&(_, id, from_above)| {
            self.c.instance(id).unwrap_or_else(|| {
                let (lo, hi) = self.c.bounds(id);
                if from_above { hi } else { lo }
            })
        });
        approximated.collect()
    }
}
