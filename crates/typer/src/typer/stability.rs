// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
use super::Typer;
use super::type_ops::TypeOps;
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// How many widening and dealiasing steps `widen_dealias` takes at most.
const MAX_WIDEN_STEPS: usize = 64;

impl TypeOps<'_> {
    /// Checks whether term `s` denotes the same value each time: not a `var`, an inline or
    /// by-name parameter, and not a method unless a stable one (dotty's `isStableMember`).
    pub fn is_stable_member(&mut self, s: SymbolId) -> bool {
        is_stable_member(self.u, s)
    }

    /// Widens and dealiases `t` until neither changes it (dotty's `widenDealias`).
    pub fn widen_dealias(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..MAX_WIDEN_STEPS {
            let widened = self.u.widen(t);
            let next = self.u.dealias(widened);
            if next == t {
                break;
            }
            t = next;
        }
        t
    }

    /// Returns `t`, or the result type of the by-name parameter it refers to, as the parts of a
    /// `try` take it.
    pub fn by_name_result(&mut self, t: TypeId) -> TypeId {
        let Some(s) = self.u.sym_of(t) else { return t };
        if self.u.symbol(s).kind != Kind::Param {
            return t;
        }
        let info = self.u.info(s);
        self.u.by_name(info).unwrap_or(t)
    }
}

impl Typer<'_> {
    /// Whether `tree` is a literal, `this`, `super`, or a path of stable members and of terms
    /// whose types are stable paths (dotty's `isStable` of a `TermRef`).
    pub fn is_stable_path(&mut self, tree: TNodeId) -> bool {
        let stable = |t: &mut Self, r| t.tpd.sym(r).is_some_and(|s| t.is_stable_member(s));
        let stable_result = |t: &mut Self, r| t.tpd.sym(r).is_some_and(|s| t.has_stable_result(s));
        match *self.tpd.tree(tree) {
            T::Literal { .. } | T::This { .. } | T::Super { .. } => true,
            T::Ident { .. } => stable(self, tree) || stable_result(self, tree),
            T::Select { qualifier, .. } => {
                (stable(self, tree) || stable_result(self, tree)) && self.is_stable_path(qualifier)
            }
            _ => false,
        }
    }

    /// Whether `tree` is a stable path or a reference of a stable path type, as an inlined call
    /// `quotes` of `quotes.type` or `r.single` of a refinement member `def single: Units.type`
    /// (dotty's `checkStable` in `typedSingletonTypeTree`).
    pub fn is_stable_reference(&mut self, tree: TNodeId) -> bool {
        let tpe = self.tpd.tpe(tree);
        self.is_stable_path(tree) || is_stable_path(self.u, tpe)
    }

    /// Whether term `s` is not a method with parameters and its type is a stable path, as
    /// `def Nil = scala.collection.immutable.Nil` or `var y: x.type` (dotty's `tp.info.isStable`
    /// with its `ExprType` case).
    fn has_stable_result(&mut self, s: SymbolId) -> bool {
        if !self.u.symbol(s).kind.is_term() {
            return false;
        }
        self.complete(s);
        has_stable_result(self.u, s)
    }

    /// Whether `tree` in a capture set of `ctx` is a reference to a term other than a variable, a
    /// method or an inline parameter (dotty's `checkStable` `captureSetException`).
    pub fn is_capability(&mut self, tree: TNodeId, ctx: Ctx) -> bool {
        let Some(s) = self.tpd.sym(tree).filter(|_| ctx.mode.is(Mode::IN_CAPTURE_SET)) else { return false };
        let sym = self.u.symbol(s);
        sym.kind.is_term()
            && sym.kind != Kind::Def
            && !sym.flags.has(tasty::tags::MUTABLE)
            && !(sym.kind == Kind::Param && sym.flags.has(tasty::tags::INLINE))
    }

    /// `t` widened while it is a by-name type or a reference to an unstable term (dotty's
    /// `widenIfUnstable`).
    pub fn widen_if_unstable(&mut self, t: TypeId) -> TypeId {
        let ty = *self.u.ty(t);
        match ty {
            Type::ByName(r) => self.widen_if_unstable(r),
            Type::Sym(_, s) if !self.u.is_type_symbol(s) && !self.is_stable_member(s) => {
                if let Some(&annotated) = self.syms.repeated_params.get(&s) {
                    return annotated;
                }
                match self.method_info(t) {
                    Some(info) if info != t => self.widen_if_unstable(info),
                    _ => t,
                }
            }
            _ => t,
        }
    }
}

/// Whether term `s` denotes the same value each time: not a variable, an inline or by-name
/// parameter, not a method unless a stable one (dotty's `isStableMember`).
pub fn is_stable_member(u: &mut Universe, s: SymbolId) -> bool {
    let sym = u.symbol(s);
    match sym.kind {
        Kind::Param if sym.flags.has(tasty::tags::INLINE) || sym.flags.has(tasty::tags::MUTABLE) => false,
        Kind::Param => {
            let info = u.info(s);
            u.by_name(info).is_none()
        }
        Kind::Val if sym.flags.has(tasty::tags::MUTABLE) => false,
        Kind::Val => {
            let info = u.info(s);
            u.by_name(info).is_none()
        }
        Kind::Def => sym.flags.has(tasty::tags::STABLE),
        _ => true,
    }
}

/// Whether `t` is a stable path: a `this`, a constant, a package, a reference to a stable
/// member through a stable prefix, or `r.single` of a refinement member `def single: Units.type`
/// (dotty's `isStable`).
pub fn is_stable_path(u: &mut Universe, t: TypeId) -> bool {
    match *u.ty(t) {
        Type::This(_)
        | Type::RecThis(_)
        | Type::Constant(..)
        | Type::Str(_)
        | Type::Package(_)
        | Type::Skolem(..) => true,
        Type::Sym(p, s) if u.symbol(s).kind.is_term() => {
            (is_stable_member(u, s) || has_stable_result(u, s))
                && p.is_none_or(|p| is_static_prefix(u, p) || is_stable_path(u, p))
        }
        Type::TermRef(p, _) => match u.resolve_ref(t) {
            Some(s) => is_stable_member(u, s) && is_stable_path(u, p),
            None => u.widen_once(t).is_some_and(|info| {
                let result = u.by_name(info).unwrap_or(info);
                result != t && is_stable_path(u, result)
            }),
        },
        Type::And(a, b) => {
            is_stable_path(u, a) && is_realizable_class(u, b)
                || is_stable_path(u, b) && is_realizable_class(u, a)
        }
        _ => false,
    }
}

/// Whether term `s` is not a method with parameters and its type, or its by-name result, is a
/// stable path, as `def Nil = Nil`, `var y: x.type` or `y: => x.type` (dotty's `tp.info.isStable`).
fn has_stable_result(u: &mut Universe, s: SymbolId) -> bool {
    let info = u.info(s);
    let result = match *u.ty(info) {
        Type::ByName(r) => r,
        Type::Method { .. } | Type::Poly { .. } => return false,
        _ => info,
    };
    is_stable_path(u, result)
}

/// Whether `t` is a class type whose arguments and abstract type members have good bounds
/// (dotty's `realizability`, `boundsRealizability`).
fn is_realizable_class(u: &mut Universe, t: TypeId) -> bool {
    let d = u.dealias(t);
    let (s, args) = match *u.ty(d) {
        Type::Sym(_, s) => (s, None),
        Type::Applied(c, args) => match *u.ty(c) {
            Type::Sym(_, s) => (s, Some(args)),
            _ => return false,
        },
        _ => return false,
    };
    let bounded = |l| u.types_of(l).iter().any(|&a| u.bounds(a).is_some());
    if u.symbol(s).kind != Kind::Class || args.is_some_and(bounded) {
        return false;
    }
    let members: Vec<SymbolId> = u.linearization(s).iter().flat_map(|&c| u.symbol(c).decls.clone()).collect();
    let types: Vec<SymbolId> = members.into_iter().filter(|&m| u.symbol(m).kind == Kind::Type).collect();
    types.into_iter().all(|m| {
        let info = u.info(m);
        match *u.ty(info) {
            Type::Alias(_) => true,
            Type::Bounds(lo, hi) => u.is_subtype(lo, hi),
            _ => false,
        }
    })
}

/// Whether prefix `p` is no prefix, a package or an object's class, not a class type as the
/// widened `o` of a `var o` is in `o.b`.
fn is_static_prefix(u: &Universe, p: TypeId) -> bool {
    match *u.ty(p) {
        Type::NoPrefix => true,
        Type::Sym(_, c) => u.symbol(c).kind == Kind::Package || u.is_module_class(c),
        _ => false,
    }
}
