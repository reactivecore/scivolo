// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Type members and local types whose lower bound does not conform to their upper one.

use super::Typer;
use super::realizable_members::MemberBounds;
use syntax::ast::Span;
use tasty::tags::{ABSTRACT, TRAIT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports the concrete class `cls` at its name `at` if it has conflicting bounds of a type
    /// parameter, as `class C[In, L, M >: L <: In]`, or of a type member declared in it or in a base
    /// class of the unit, as `object O { type T >: Any <: Nothing }` (dotty's
    /// `checkRealizableBounds`).
    pub fn check_realizable_bounds(&mut self, cls: SymbolId, at: Span) {
        if !self.is_instantiable(cls) {
            return;
        }
        let bases = self.u.linearization(cls).into_iter().filter(|&b| self.syms.is_script(b));
        let decls: Vec<SymbolId> = bases.flat_map(|b| self.u.symbol(b).decls.iter().copied()).collect();
        let outer = self.u.set_comparison_owner(Some(cls));
        let conflicting = self.conflicting_param(cls).is_some()
            || decls
                .into_iter()
                .any(|d| self.u.symbol(d).kind == Kind::Type && self.has_conflicting_bounds(d));
        if !conflicting {
            self.check_good_member_bounds(cls);
        }
        self.u.set_comparison_owner(outer);
        if conflicting {
            self.report_bounds_problem(cls, at);
        }
    }

    /// Reports each type member declared in `cls` whose bounds conflict outside the method body
    /// around `cls`, as `N` of `def f[A, B, M >: A <: B] = { class K { type N >: A <: B } }`.
    fn check_good_member_bounds(&mut self, cls: SymbolId) {
        for d in self.u.symbol(cls).decls.clone() {
            if self.u.symbol(d).kind == Kind::Type
                && let Some(&id) = self.syms.def_trees.get(&d)
            {
                self.check_good_bounds(d, self.ast.span(id).focus());
            }
        }
    }

    /// Reports at `at` why concrete class `cls` cannot be instantiated, for the first of its type
    /// members, own or inherited, with conflicting bounds and its base types with conflicting
    /// arguments. Accepts an abstract class or trait; refuses a conflict not found again.
    pub fn report_unrealizable(&mut self, cls: SymbolId, at: Span) {
        if self.is_instantiable(cls) && !self.report_bounds_problem(cls, at) {
            self.unsupported_at(at, "concrete class with conflicting bounds of a type member");
        }
    }

    /// Whether `cls` is neither abstract nor a trait.
    fn is_instantiable(&self, cls: SymbolId) -> bool {
        let flags = &self.u.symbol(cls).flags;
        !flags.has(ABSTRACT) && !flags.has(TRAIT)
    }

    /// Reports at `at` that `cls` has conflicting bounds or base types, if it has, seen from
    /// inside, where its opaque types are their aliases; returns whether it has.
    fn report_bounds_problem(&mut self, cls: SymbolId, at: Span) -> bool {
        let this = self.u.this_type(cls);
        let outer = self.u.set_comparison_owner(Some(cls));
        let problem = self.conflicting_param(cls).or_else(|| self.member_or_base_problem(this));
        self.u.set_comparison_owner(outer);
        let Some(why) = problem else { return false };
        let class = self.syms.described(self.u, cls);
        self.error_at(at, format!("{class} cannot be instantiated since it{why}"));
        true
    }

    /// Determines why the bounds of a type parameter of `cls` conflict, seen from inside `cls`.
    fn conflicting_param(&mut self, cls: SymbolId) -> Option<String> {
        self.u.type_params(cls).into_iter().find_map(|p| {
            let info = self.u.info(p);
            let bounds = self.u.bounds(info)?;
            self.conflicting_bounds(&MemberBounds {
                name: self.u.symbol(p).name.clone(),
                bounds: vec![bounds],
            })
        })
    }

    /// Reports opaque type `sym` whose alias `alias` does not lie within its bounds `lo` and `hi`:
    /// at the name of its class if that is concrete, as for
    /// `object O { opaque type T <: String = Int }` (dotty's `checkRealizableBounds`), else at its
    /// right-hand side `rhs` (`PostTyper`).
    pub fn report_opaque_outside_bounds(
        &mut self,
        sym: SymbolId,
        rhs: Span,
        alias: TypeId,
        (lo, hi): (TypeId, TypeId),
    ) {
        let owner = self.u.symbol(sym).owner.filter(|&o| self.is_instantiable(o));
        let shown = self.u.show_user(alias);
        let Some(cls) = owner else {
            let bounds = self.u.intern_type(Type::Bounds(lo, hi));
            let text = format!("type {shown} outside bounds {}", self.u.show_user(bounds));
            return self.error_at(rhs, text);
        };
        let nothing = self.u.class_symbol(lo) == Some(self.u.defn().nothing);
        let lo = if nothing { shown.clone() } else { format!("{} | {shown}", self.u.show_user(lo)) };
        let hi = match self.u.class_symbol(hi) == Some(self.u.defn().any) {
            true => shown,
            false => format!("{shown} & {}", self.u.show_user(hi)),
        };
        let (class, name) = (self.syms.described(self.u, cls), self.u.symbol(sym).name.clone());
        let text = format!(
            "{class} cannot be instantiated since it has a member {name} with possibly conflicting bounds \
             {lo} <: ... <: {hi}"
        );
        let at = self.syms.def_trees.get(&cls).map_or(rhs, |&d| self.ast.span(d).focus());
        self.error_at(at, text);
    }

    /// Reports the type `sym` at its name `at` if its bounds conflict (dotty's
    /// `checkGoodBounds`).
    pub fn check_good_bounds(&mut self, sym: SymbolId, at: Span) {
        if self.without_body_relations(|t| t.has_conflicting_bounds(sym)) {
            let info = self.u.info(sym);
            let (name, bounds) = (self.u.symbol(sym).name.clone(), self.u.show_user(info));
            self.post_typer_error(at, format!("type {name} has possibly conflicting bounds {bounds}").into());
        }
    }

    /// Whether the lower bound of type `sym` does not conform to its upper one.
    fn has_conflicting_bounds(&mut self, sym: SymbolId) -> bool {
        let info = self.u.info(sym);
        self.u.bounds(info).is_some_and(|(lo, hi)| !self.u.is_subtype(lo, hi))
    }
}
