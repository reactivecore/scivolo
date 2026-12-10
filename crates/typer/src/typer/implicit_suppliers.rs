//! The implicits that may supply a type: those whose class and type arguments may fit it.

use super::implicits::class_through_opaque;
use super::refl_supplier::REFL;
use super::{SearchSite, Typer};
use crate::ctx::Ctx;
use tasty::tags::{ABSTRACT, FINAL, GIVEN, IMPLICIT, TRAIT};
use tasty::{Kind, SymbolId, Type, TypeId};

/// The classes a type argument may conform to or from without deriving: the top and bottom
/// classes, and the universal traits of value classes.
const UNRELATABLE: &[&str] = &[
    "scala.Any",
    "scala.AnyVal",
    "scala.Matchable",
    "scala.Nothing",
    "scala.Null",
    "java.lang.Object",
    "scala.Singleton",
];
/// The implicit conversion of `Predef` that dotty's message never names as convertible.
const CONFORMS: &str = "scala.Predef$.$conforms";

/// The implicits that may supply a type, and whether one of the context may be converted to it.
pub struct Suppliers {
    /// Each implicit that may supply the type, with whether the search sees it (of the context or
    /// the implicit scope).
    pub found: Vec<(SymbolId, bool)>,
    /// Each implicit the search sees that may supply the type but for the bounds of its type
    /// parameters, which dotty tries and reports as not matching.
    pub bounded: Vec<SymbolId>,
    /// Whether an implicit value of the context may be converted to the type, which dotty's
    /// message notes.
    pub convertible: bool,
    /// Whether an implicit of an object dotty's import suggestions search, which its message
    /// names, may supply the type.
    pub suggested: bool,
    /// The implicits the search sees, of the context and of the implicit scope.
    pub seen: Vec<SymbolId>,
}

impl Typer<'_> {
    /// Finds the implicits of the unit but its parameters, of the context of `site` and of the
    /// implicit scope of `formal` that may supply `formal`, of class `c`: those not of a class
    /// unrelated to `c`, of another monomorphic type, of type arguments no instantiation fits, or
    /// a conversion where `c` is a concrete class; and whether an implicit of the context may be
    /// converted to `formal`, never after dotty's typer.
    pub fn suppliers(&mut self, formal: TypeId, c: SymbolId, site: SearchSite) -> Option<Suppliers> {
        let ctx = site.ctx;
        let implicit = |t: &mut Self, s: SymbolId| {
            let sym = t.u.symbol(s);
            sym.kind.is_term() && sym.kind != Kind::Param && (sym.flags.has(IMPLICIT) || sym.flags.has(GIVEN))
        };
        let mut unit: Vec<SymbolId> = self.syms.flags.keys().copied().collect();
        unit.retain(|&s| implicit(self, s) && !self.out_of_scope(s, ctx));
        let visible = self.contextual_implicits(ctx, &mut |_, _| true).ok()?;
        let scope = self.implicit_scope(formal).ok()?;
        let visible: Vec<SymbolId> = visible.into_iter().flatten().map(|c| c.sym).collect();
        let seen: Vec<SymbolId> = visible.iter().copied().chain(scope.into_iter().map(|c| c.sym)).collect();
        let suggested = self.any_object_member(ctx, |t, d| {
            !seen.contains(&d) && implicit(t, d) && !t.cannot_supply(d, c, formal, true)
        });
        let (mut found, mut bounded) = (Vec::new(), Vec::new());
        for s in seen.iter().copied().chain(unit.into_iter().filter(|s| !seen.contains(s))) {
            if found.iter().any(|&(o, _)| o == s) || bounded.contains(&s) {
                continue;
            }
            if !self.cannot_supply(s, c, formal, true) {
                found.push((s, seen.contains(&s)));
            } else if seen.contains(&s) && !self.cannot_supply(s, c, formal, false) {
                bounded.push(s);
            }
        }
        let convertible = !site.after_typer && visible.into_iter().any(|s| self.convertible(s, formal, ctx));
        Some(Suppliers { found, bounded, convertible, suggested, seen })
    }

    /// Whether `s` is local to a method or function that does not enclose `ctx`, as an implicit
    /// val in the body of another closure.
    fn out_of_scope(&self, s: SymbolId, ctx: Ctx) -> bool {
        let local = |o: SymbolId| self.u.symbol(o).is_term() && self.u.symbol(o).kind != Kind::Package;
        let Some(o) = self.u.symbol(s).owner.filter(|&o| local(o)) else { return false };
        !std::iter::successors(Some(ctx.owner), |&c| self.u.symbol(c).owner).any(|c| c == o)
    }

    /// Whether implicit value `s` of the context, not a conversion nor `$conforms`, may be
    /// converted to `formal` (dotty's `ignoredConvertibleImplicits`).
    fn convertible(&mut self, s: SymbolId, formal: TypeId, ctx: Ctx) -> bool {
        let info = self.u.info(s);
        if self.u.poly(info).is_some_and(|p| self.u.method(p.result).is_some()) {
            return false;
        }
        let (result, conversion) = self.implicit_result(s);
        let conforms = self.u.full_name(s) == CONFORMS;
        !conversion && !conforms && self.view_may_apply(result, formal, ctx)
    }

    /// The result type of implicit `s` after its type and implicit parameters, widened and
    /// dealiased, and whether it takes explicit parameters too, as a conversion does.
    fn implicit_result(&mut self, s: SymbolId) -> (TypeId, bool) {
        let (mut t, mut conversion) = (self.u.info(s), false);
        loop {
            if let Type::Poly { result, .. } = *self.u.ty(t) {
                t = result;
                continue;
            }
            let Some(m) = self.u.method(t) else { break };
            conversion |= !m.implicit;
            t = m.result;
        }
        let t = self.u.widen(t);
        (self.u.dealias(t), conversion)
    }

    /// Whether implicit `s` is of a class not deriving from `c`, of a monomorphic type other than
    /// `formal` if fully defined, of type arguments no instantiation fits to those of `formal` (within the bounds
    /// of its type parameters if `bounds`), or a conversion while `c`, a concrete class, is no
    /// function type it may expand to.
    pub fn cannot_supply(&mut self, s: SymbolId, c: SymbolId, formal: TypeId, bounds: bool) -> bool {
        self.complete_declared(s);
        let info = self.u.info(s);
        let poly = matches!(self.u.ty(info), Type::Poly { .. });
        let (t, conversion) = self.implicit_result(s);
        let flags = self.u.symbol(c).flags;
        if conversion && !flags.has(TRAIT) && (!flags.has(ABSTRACT) || flags.has(FINAL)) {
            return true;
        }
        let mut parent = t;
        while let Type::Refined(p, ..) | Type::Rec(_, p) = *self.u.ty(parent) {
            parent = self.u.dealias(p);
        }
        let Some(class) = class_through_opaque(self, parent) else { return false };
        if !self.u.derives_from(class, c) {
            return true;
        }
        if self.u.full_name(s) == REFL {
            return self.unrelated_args(formal).unwrap_or(false);
        }
        !poly && self.is_fully_defined(t) && self.is_fully_defined(formal) && !self.u.is_subtype(t, formal)
            || poly && self.unrelated_class_args(t, (c, s), formal, bounds)
    }

    /// Whether `t`, the result of polymorphic implicit `s`, and `formal`, both seen as class `c`,
    /// have type arguments at one position that no instantiation of `t` relates: classes neither
    /// of which derives from the other, as `Ord[List[T]]` and `Ord[Foo]`; or, if `bounds`, at a
    /// position not covariant, a type parameter of `s` (or one applied) whose upper bound is of a class that
    /// the class of `formal`'s argument does not derive from, as `W[M[K, V]]` with
    /// `M[A, B] <: Map[A, B]` and `W[Int]`.
    fn unrelated_class_args(
        &mut self,
        t: TypeId,
        (c, s): (SymbolId, SymbolId),
        formal: TypeId,
        bounds: bool,
    ) -> bool {
        let (Some(a), Some(b)) = (self.u.base_type(t, c), self.u.base_type(formal, c)) else { return false };
        let (Some((_, a)), Some((_, b))) = (
            self.u.applied(a).map(|(x, y)| (x, y.to_vec())),
            self.u.applied(b).map(|(x, y)| (x, y.to_vec())),
        ) else {
            return false;
        };
        let variances = self.u.variances(c);
        let ordinary = |u: &mut tasty::Universe, k: SymbolId| !UNRELATABLE.contains(&u.full_name(k).as_str());
        a.into_iter().zip(b).enumerate().any(|(i, (x, y))| {
            let x = self.u.dealias(x);
            let y = self.u.dealias(y);
            let Some(cy) = self.types().direct_class(y).filter(|&k| ordinary(self.u, k)) else {
                return false;
            };
            if let Some(cx) = self.types().direct_class(x) {
                return ordinary(self.u, cx) && !self.u.derives_from(cx, cy) && !self.u.derives_from(cy, cx);
            }
            let bound = self.bound_class(x, s).filter(|&k| bounds && ordinary(self.u, k));
            matches!(variances.get(i), Some(0 | -1)) && bound.is_some_and(|k| !self.u.derives_from(cy, k))
        })
    }

    /// The class of the upper bound of `x`, a type parameter of polymorphic implicit `s` or one
    /// applied, as `Map` for `M[K, V]` of `[K, V, M[A, B] <: Map[A, B]]`: a parameter of its
    /// polymorphic type, or the symbol of one of its type parameters, as read from TASTy.
    fn bound_class(&mut self, x: TypeId, s: SymbolId) -> Option<SymbolId> {
        let tycon = self.u.applied(x).map_or(x, |(tycon, _)| tycon);
        let info = self.u.info(s);
        let bounds = match (*self.u.ty(tycon), *self.u.ty(info)) {
            (Type::Sym(None, p), _) if self.u.symbol(p).owner == Some(s) => self.u.info(p),
            (_, Type::Poly { binder, params, .. }) => {
                let (_, i) = self.u.param_ref(tycon).filter(|&(b, _)| b == binder)?;
                self.u.params_of(params).get(i as usize)?.1
            }
            _ => return None,
        };
        let upper = |u: &tasty::Universe, t: TypeId| u.bounds(t).map_or(t, |(_, hi)| hi);
        let hi = upper(self.u, bounds);
        let hi = self.u.lambda(hi).map_or(hi, |l| l.result);
        let hi = upper(self.u, hi);
        let hi = self.u.dealias(hi);
        self.types().direct_class(hi)
    }
}
