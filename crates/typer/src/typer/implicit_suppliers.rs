//! The implicits that may supply a type: those whose class and type arguments may fit it.

use super::implicits::{SYNTHESIZED, class_through_opaque};
use super::refl_supplier::REFL;
use super::{SearchSite, Typer};
use crate::ctx::Ctx;
use tasty::tags::{GIVEN, IMPLICIT};
use tasty::{Kind, SymbolId, Type, TypeId};

/// The implicit conversion of `Predef` that dotty's message never names as convertible.
const CONFORMS: &str = "scala.Predef$.$conforms";
/// The classes whose instances dotty's typer makes besides those of `SYNTHESIZED`.
const CAPABILITIES: &[&str] = &["scala.CanThrow"];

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

impl Suppliers {
    /// Whether no implicit may supply the type nor be converted to it.
    pub fn is_empty(&self) -> bool {
        self.found.is_empty() && self.bounded.is_empty() && !self.convertible && !self.suggested
    }
}

impl Typer<'_> {
    /// Finds the implicits of the unit but its parameters, of the context of `site` and of the
    /// implicit scope of `formal` that may supply `formal`: those not of a class unrelated to its
    /// class, of another monomorphic type, of type arguments no instantiation fits, or a
    /// conversion; and whether an implicit of the context may be converted to `formal`, never
    /// after dotty's typer. `None` for a type the search answers otherwise (`searched_class`).
    pub fn suppliers_of(&mut self, formal: TypeId, site: SearchSite) -> Option<Suppliers> {
        let c = self.searched_class(formal)?;
        let ctx = site.ctx;
        let implicit = |t: &mut Self, s: SymbolId| {
            let sym = t.u.symbol(s);
            sym.kind.is_term() && sym.kind != Kind::Param && (sym.flags.has(IMPLICIT) || sym.flags.has(GIVEN))
        };
        let visible = self.contextual_implicits(ctx, &mut |_, _| true).ok()?;
        let scope = self.implicit_scope(formal).ok()?;
        let visible: Vec<SymbolId> = visible.into_iter().flatten().map(|c| c.sym).collect();
        let mut unit: Vec<SymbolId> = self.syms.flags.keys().copied().collect();
        unit.retain(|&s| implicit(self, s) && !self.out_of_scope(s, &visible));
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
        let convertible = !ctx.after_typer && visible.into_iter().any(|s| self.convertible(s, formal, ctx));
        Some(Suppliers { found, bounded, convertible, suggested, seen })
    }

    /// The class of `formal`, or of the right-hand side of `formal` as an opaque type, if it is a
    /// class type the search answers by candidates alone: not an object's class, a function, nor
    /// one the compiler synthesizes.
    pub fn searched_class(&mut self, formal: TypeId) -> Option<SymbolId> {
        let c = class_through_opaque(self, formal)?;
        let name = self.u.full_name(c);
        let function = name.starts_with("scala.Function") || name.starts_with("scala.ContextFunction");
        let special = function
            || self.u.is_module_class(c)
            || self.u.linearization(c).into_iter().any(|b| {
                let name = self.u.full_name(b);
                SYNTHESIZED.contains(&name.as_str()) || CAPABILITIES.contains(&name.as_str())
            });
        (!special).then_some(c)
    }

    /// Whether `s` is local to a method or function and not among the implicits `visible` to the
    /// search, as an implicit val in the body of another closure or in a block that does not
    /// enclose the search.
    fn out_of_scope(&self, s: SymbolId, visible: &[SymbolId]) -> bool {
        let local = |o: SymbolId| self.u.symbol(o).is_term() && self.u.symbol(o).kind != Kind::Package;
        self.u.symbol(s).owner.is_some_and(local) && !visible.contains(&s)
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
    /// `formal` if both are fully defined, else of type arguments no instantiation fits to those of
    /// `formal` (within the bounds of its type parameters if `bounds`), or a conversion: dotty's
    /// `valueTypeCandidateKind` tries one only for a function type, and `c` is a class of
    /// `searched_class`, never a function.
    pub fn cannot_supply(&mut self, s: SymbolId, c: SymbolId, formal: TypeId, bounds: bool) -> bool {
        self.complete_declared(s);
        let info = self.u.info(s);
        let poly = matches!(self.u.ty(info), Type::Poly { .. });
        let (t, conversion) = self.implicit_result(s);
        if conversion {
            return true;
        }
        self.value_cannot_supply(t, (c, s), formal, (poly, bounds))
    }

    /// `cannot_supply` for a value of type `t` of implicit `s`, polymorphic if `poly`; one of an
    /// intersection, as `Order[Int] & Hash[Int]`, if neither side can supply.
    fn value_cannot_supply(
        &mut self,
        t: TypeId,
        (c, s): (SymbolId, SymbolId),
        formal: TypeId,
        (poly, bounds): (bool, bool),
    ) -> bool {
        let mut parent = self.u.dealias(t);
        while let Type::Refined(p, ..) | Type::Rec(_, p) = *self.u.ty(parent) {
            parent = self.u.dealias(p);
        }
        if let Type::And(a, b) = *self.u.ty(parent) {
            return [a, b].into_iter().all(|t| self.value_cannot_supply(t, (c, s), formal, (poly, bounds)));
        }
        let Some(class) = class_through_opaque(self, parent) else { return false };
        if !self.u.derives_from(class, c) {
            return true;
        }
        if self.u.full_name(s) == REFL {
            return self.unrelated_args(formal).unwrap_or(false);
        }
        let defined = !poly && self.is_fully_defined(t) && self.is_fully_defined(formal);
        defined && !self.u.is_subtype(t, formal)
            || !defined && self.unrelated_class_args(t, (c, s), formal, bounds)
    }
}
