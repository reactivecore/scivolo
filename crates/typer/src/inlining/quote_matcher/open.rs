// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuoteMatcher.scala
//! Higher-order term holes: an open scrutinee term matched, then made a closure over the
//! scrutinee's definitions the hole's arguments capture (dotty's `MatchResult.OpenTree`).

use super::{Captured, Hole, Matched, Matcher};
use crate::tpd::{List, TNodeId, Tpd, Tree as T};
use crate::unpickle::Refusal;
use tasty::{Kind, SymbolId, Universe};

impl Matcher<'_> {
    /// `scrutinee =?= $hole[T, targs](args)`: the scrutinee if it refers to no definition the
    /// pattern pairs but those the identifiers `args` and the type parameters `targs` capture.
    pub fn open(&mut self, s: TNodeId, targs: List, args: List) -> Matched {
        let shape = "a higher-order hole capturing other than identifiers";
        let [arg] = self.tpd.items(args)[..] else { return Err(shape) };
        let seq = match *self.tpd.tree(arg) {
            T::Typed { expr, .. } => expr,
            _ => arg,
        };
        let T::SeqLiteral { elems, .. } = *self.tpd.tree(seq) else { return Err(shape) };
        let mut params = Vec::new();
        for &a in self.tpd.items(elems) {
            let id = self.captured_ident(a);
            let (T::Ident { .. }, Some(p)) = (self.tpd.tree(id), self.tpd.sym(id)) else { return Err(shape) };
            let Some(&(captured, _)) = self.env.iter().find(|&&(_, b)| b == p) else { return Err(shape) };
            let eta = match self.u.symbol(captured).kind {
                Kind::Def => {
                    let info = self.u.info(captured);
                    if self.u.poly(info).is_some() {
                        return Err("a higher-order hole capturing a polymorphic method");
                    }
                    Some(self.tpd.get(a).tpe.ok_or(shape)?)
                }
                _ => None,
            };
            params.push(Captured { name: self.u.symbol(p).name.clone(), sym: captured, eta });
        }
        let mut tparams = Vec::new();
        if let Some(&targs) = self.tpd.items(targs).get(1) {
            for t in unrolled(self.u, self.tpd, targs)? {
                let p = self.tpd.get(t).tpe.and_then(|t| self.u.sym_ref(t));
                let Some((None, p)) = p else { return Err(shape) };
                let Some(&(captured, _)) = self.env.iter().find(|&&(_, b)| b == p) else { return Err(shape) };
                tparams.push(captured);
            }
        }
        let captured: Vec<SymbolId> = params.iter().map(|c| c.sym).chain(tparams.iter().copied()).collect();
        if self.refers_to_env(s, &captured) {
            return Ok(false);
        }
        self.matched.push(Hole::Open(s, params, tparams));
        Ok(true)
    }

    /// Whether `s` refers to a scrutinee definition the environment pairs, but for `except`, by
    /// an identifier or in a type tree (dotty's `freePatternVars`).
    pub fn refers_to_env(&mut self, s: TNodeId, except: &[SymbolId]) -> bool {
        let (tpd, env) = (&*self.tpd, &self.env);
        let free = |x: SymbolId| !except.contains(&x) && env.iter().any(|&(e, _)| e == x);
        let mut types = Vec::new();
        let found = tpd.fold(false, s, &mut |found, t| match tpd.tree(t) {
            T::Ident { .. } => found || tpd.sym(t).is_some_and(free),
            T::TypeTree { .. } => {
                types.extend(tpd.get(t).tpe);
                found
            }
            _ => found,
        });
        let mut mentioned = false;
        for t in types {
            self.u.map_type(t, &mut |u, part| {
                mentioned |= matches!(u.sym_ref(part), Some((None, x)) if free(x));
                None
            });
        }
        found || mentioned
    }

    /// The identifier a higher-order hole's argument `t` captures, through applications,
    /// ascriptions and eta expansions (dotty's `getCapturedIdent`).
    fn captured_ident(&self, t: TNodeId) -> TNodeId {
        match *self.tpd.tree(t) {
            T::Apply { fun: inner, .. } | T::Typed { expr: inner, .. } => self.captured_ident(inner),
            T::Block { stats, expr } if matches!(self.tpd.tree(expr), T::Closure { .. }) => {
                match self.tpd.items(stats).first().map(|&d| self.tpd.tree(d)) {
                    Some(&T::DefDef { rhs: Some(rhs), .. }) => self.captured_ident(rhs),
                    _ => t,
                }
            }
            _ => t,
        }
    }
}

/// Unrolls the type tree `t` of nested pairs `KCons[T1, ... KNil]`, `T1 *: ... *: EmptyTuple`
/// or tuple `(T1, ..., Tn)` into the type trees `T1`, ..., `Tn` (dotty's
/// `unrollHkNestedPairsTypeTree`). Refuses a tree of another shape, e.g. a type tree of an
/// applied type.
fn unrolled(u: &mut Universe, tpd: &Tpd, t: TNodeId) -> Result<Vec<TNodeId>, Refusal> {
    let refusal = "a higher-order hole whose type arguments are no tree of nested pairs";
    let T::AppliedTypeTree { tpt, args } = *tpd.tree(t) else {
        let empty = tpd.get(t).tpe.is_some_and(|e| u.applied(e).is_none());
        return if empty { Ok(Vec::new()) } else { Err(refusal) };
    };
    let args = tpd.items(args).to_vec();
    let class = tpd.get(tpt).tpe.and_then(|c| u.class_symbol(c));
    let tuple = class.is_some_and(|c| {
        let name = u.full_name(c);
        name.strip_prefix(crate::defn::TUPLE)
            .is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=22).contains(&n)))
    });
    match args[..] {
        _ if tuple => Ok(args),
        [head, tail] => Ok([vec![head], unrolled(u, tpd, tail)?].concat()),
        _ => Err(refusal),
    }
}

#[cfg(test)]
mod tests {
    use super::unrolled;
    use crate::tpd::{TNodeId, Tpd, Tree as T};
    use syntax::ast::Span;
    use tasty::{ANY, Flags, Kind, NOTHING, Symbol, Type, TypeId, Universe};

    /// A reference to a new class `name`.
    fn class(u: &mut Universe, name: &str) -> TypeId {
        let owner = Some(u.root());
        let decls = Vec::new();
        let s = u.define(Symbol {
            name: name.into(),
            kind: Kind::Class,
            owner,
            flags: Flags::default(),
            target: None,
            is_extern: false,
            name_kind: tasty::NameKind::Simple,
            decls,
            tree: None,
        });
        let bounds = u.intern_type(Type::Bounds(NOTHING, ANY));
        u.set_info(s, bounds);
        u.intern_type(Type::Sym(None, s))
    }

    fn type_tree(tpd: &mut Tpd, tpe: TypeId) -> TNodeId {
        tpd.node(T::TypeTree { inferred: false }, Span::NONE, Some(tpe), None)
    }

    fn applied_tree(tpd: &mut Tpd, u: &mut Universe, tycon: TypeId, args: &[TNodeId]) -> TNodeId {
        let types: Vec<_> = args.iter().map(|&a| tpd.get(a).tpe.expect("typed")).collect();
        let tpe = u.intern_applied(tycon, &types);
        let tpt = type_tree(tpd, tycon);
        let args = tpd.list(args);
        tpd.node(T::AppliedTypeTree { tpt, args }, Span::NONE, Some(tpe), None)
    }

    #[test]
    fn nested_pairs_unroll_and_other_shapes_are_refused() {
        let (mut u, mut tpd) = (Universe::empty(), Tpd::default());
        let [cons, nil, a] = ["KCons", "KNil", "A"].map(|n| class(&mut u, n));
        let (a, nil) = (type_tree(&mut tpd, a), type_tree(&mut tpd, nil));
        let pairs = applied_tree(&mut tpd, &mut u, cons, &[a, nil]);
        assert_eq!(unrolled(&mut u, &tpd, pairs), Ok(vec![a]));

        let pairs_type = tpd.get(pairs).tpe.expect("typed");
        let opaque = type_tree(&mut tpd, pairs_type);
        assert!(unrolled(&mut u, &tpd, opaque).is_err(), "a type tree of KCons[A, KNil]");
        let one = applied_tree(&mut tpd, &mut u, cons, &[a]);
        assert!(unrolled(&mut u, &tpd, one).is_err(), "KCons[A]");
    }
}
