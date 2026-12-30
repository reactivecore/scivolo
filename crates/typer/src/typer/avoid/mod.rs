// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Types without references to local symbols (dotty's `ensureNoLocalRefs`, `TypeOps.avoid`).

mod applied;
mod class_bound;
pub(crate) mod class_param;
mod map;
mod match_type;
mod select;
mod variable;

use crate::tpd::{TNodeId, Tree as T};
use crate::typer::{Pt, Refusal, Typer};
use tasty::{SymbolId, Type, TypeId, Universe, VarId};

/// One approximation of a type by a type that no longer mentions definitions going out of scope
/// (dotty's `AvoidMap`), as the type of `{ class C; val c = new C; c }` becomes a type the code
/// outside the block can name. It gives up when the type mentions an opaque type whose bounds
/// are unknown, or comes back to a definition or bound it is already expanding, as a local class
/// whose members mention the class itself. A nested part is approximated by a copy that tracks
/// what is being expanded there.
#[derive(Clone, Copy)]
pub struct Avoid<'a> {
    /// The definitions going out of scope.
    locals: &'a [SymbolId],
    /// The opaque types whose bounds are unknown.
    opaque: &'a [SymbolId],
    /// The local definitions being expanded.
    visiting: &'a [SymbolId],
    /// The type members whose bounds are being expanded.
    expanding: &'a [SymbolId],
    /// The type member whose own declared bounds are being read: a reference back to it stands
    /// for any type (dotty's `LazyRef` of an F-bound).
    own: Option<SymbolId>,
    /// Whether the bound of a type variable is being read: type variables in it stay as they are.
    in_var_bound: bool,
}

impl<'a> Avoid<'a> {
    /// Starts an approximation that avoids `locals` and gives up on the opaque types `opaque`.
    pub fn new(locals: &'a [SymbolId], opaque: &'a [SymbolId]) -> Self {
        Avoid { locals, opaque, visiting: &[], expanding: &[], own: None, in_var_bound: false }
    }

    /// Copies the approximation for a part outside the bounds of the member being expanded.
    fn elsewhere(self) -> Self {
        Avoid { own: None, ..self }
    }
}

impl Typer<'_> {
    /// `{ defs; tree }`, or `tree` if there are no definitions (dotty's `wrapDefs`), its type
    /// avoiding the definitions (dotty's `avoidingType`); outside the subset if it still refers
    /// to them or is not a supertype of the original, whose variables are constrained to make it
    /// one, as `B <: List[Any]` of `Buf[B]` with `B >: List[$1$.T]`.
    pub fn wrap_defs(&mut self, defs: Vec<TNodeId>, tree: TNodeId) -> TNodeId {
        if defs.is_empty() {
            return tree;
        }
        let span = defs.iter().fold(self.tpd.span(tree), |s, &d| s.union(self.tpd.span(d)));
        let span = syntax::ast::Span::synthetic(span.start(), span.end());
        let syms: Vec<SymbolId> = defs.iter().filter_map(|&d| self.tpd.sym(d)).collect();
        let original = self.tpd.get(tree).tpe.map(|t| self.zonk(t));
        let tpe = original.map(|t| {
            let avoided = Avoid::new(&syms, &[]).run(self, t, 1);
            match avoided {
                Some(a) if self.refers_to(t, &syms) || self.types().var_bounds_refer_to(t, &syms) => {
                    self.normalized(a.hi())
                }
                _ => t,
            }
        });
        let widened = original
            .zip(tpe)
            .is_some_and(|(t, a)| t != a && !self.u.is_subtype(t, a) && !self.conforms(t, a));
        if widened || tpe.is_some_and(|t| self.refers_to(t, &syms)) {
            self.unsupported_at(span, "type of a lifted call referring to a lifted value");
        }
        let stats = self.tpd.list(&defs);
        self.tpd.node(T::Block { stats, expr: tree }, span, tpe, None)
    }

    /// Approximates `inst`, an instance of `v` found from its lower bound if `from_below`, by a
    /// type without the values lifted out of an expression in the scope `v` was made in (dotty's
    /// `fixLevels`): `Any` for `$1$.A` of `f(g.encode)`, eta-expanded to
    /// `{ val $1$ = g; a => $1$.encode(a) }` with result type `$1$.A`.
    pub fn without_lifted(&mut self, v: VarId, inst: TypeId, from_below: bool) -> Result<TypeId, Refusal> {
        let lifted = self.constraint.lifted_beyond(self.u, v, inst);
        if lifted.is_empty() {
            return Ok(inst);
        }
        match Avoid::new(&lifted, &[]).run(self, inst, if from_below { 1 } else { -1 }) {
            Some(a) => Ok(if from_below { a.hi() } else { a.lo() }),
            None => Err(Refusal::gap("type variable instantiated to a type with a lifted value")),
        }
    }

    /// Checks whether `expr` mentions the `lifted` values only in the bounds of type variables made
    /// before them, which `without_lifted` avoids when they are instantiated.
    pub fn lifted_only_in_older_vars(&mut self, expr: TNodeId, lifted: &[SymbolId]) -> bool {
        let tpe = self.tpd.tpe(expr);
        let tpe = self.zonk(tpe);
        let vars = self.open_vars(tpe);
        !self.types().escapes(tpe, lifted)
            && vars.iter().all(|&v| !lifted.iter().any(|&s| self.constraint.made_after(v, s)))
    }

    /// Block result `expr`, ascribed a type without references to `locals` if its own has some
    /// (dotty's `ensureNoLocalRefs`): the upper approximation of `TypeOps.avoid`, or `pt` if that
    /// does not conform to `pt`; `None` if a reference remains, the approximation is out of the
    /// subset, a type of `opaque`, whose bounds are unknown, is reached, or the approximation is an
    /// intersection, also as a glb, that does not conform to a `pt` refining a type member although
    /// the type of `expr` does. Without an expected type, the variables of the type made inside the
    /// scope are moved out of it first (`leveled_out_of`).
    pub fn no_local_refs(
        &mut self,
        expr: TNodeId,
        locals: &[SymbolId],
        opaque: &[SymbolId],
        pt: Pt,
    ) -> Option<TNodeId> {
        let tpe = self.tpd.tpe(expr);
        let tpe = self.zonk(tpe);
        if !self.types().escapes(tpe, locals)
            && !self.types().var_bounds_refer_to(tpe, locals)
            && !self.types().var_bounds_refer_to_classes(tpe, locals)
        {
            let leveled = !matches!(pt, Pt::Any) || self.leveled_out_of(tpe, locals);
            return leveled.then_some(expr);
        }
        let avoided = Avoid::new(locals, opaque).run(self, tpe, 1)?.hi();
        let mut avoided = self.normalized(avoided);
        if let Pt::Type(p) = pt
            && let p = self.zonk(p)
            && self.is_fully_defined(p)
            && !self.u.is_subtype(avoided, p)
        {
            let met = match *self.u.ty(avoided) {
                Type::And(a, b) => self.u.glb(a, b),
                _ => avoided,
            };
            if matches!(self.u.ty(met), Type::And(..))
                && refines_type_member(self.u, p)
                && self.u.is_subtype(tpe, p)
            {
                return None;
            }
            avoided = p;
        }
        let checked = self.without_rec_refinements(avoided);
        let checked = class_bound::rec_this_replaced(self.u, avoided, checked, tpe);
        let checked = class_bound::without_var_refinements(self.u, checked, locals);
        if self.refers_to(avoided, locals)
            || self.types().var_bounds_refer_to(avoided, locals)
            || !self.types().frozen_conforms(tpe, checked)
        {
            return None;
        }
        Some(self.ascribed(expr, avoided))
    }

    /// Moves the variables of block type `tpe` made inside the scope of `locals` and
    /// bounded by types mentioning them, out of that scope with those bounds avoided (dotty's
    /// `atLevel` when the block's type is interpolated in the enclosing scope), as `A >: x.type`
    /// of `{ val x: Int = 1; new Inv(x) }` becomes `A >: Int`; false if a bound cannot do without
    /// them.
    fn leveled_out_of(&mut self, tpe: TypeId, locals: &[SymbolId]) -> bool {
        let Some(&first) = locals.iter().min_by_key(|s| s.0) else { return true };
        if !self.types().all_var_bounds_refer_to(tpe, locals) {
            return true;
        }
        let mut at = self.constraint.here(self.u);
        at.born = first;
        self.constraint.leveled(self.u, tpe, at)
    }
}

/// Checks whether `t` is a refinement of a type member, also below other refinements
/// (`A { type Q = Int }`).
fn refines_type_member(u: &mut Universe, t: TypeId) -> bool {
    let mut t = u.dealias(t);
    while let Type::Refined(parent, _, info) = *u.ty(t) {
        if matches!(u.ty(info), Type::Alias(_) | Type::Bounds(..)) {
            return true;
        }
        t = parent;
    }
    false
}

/// Checks whether `t` is a singleton type: a path, `this`, a constant or a skolem.
pub fn is_path(u: &mut Universe, t: TypeId) -> bool {
    match *u.ty(t) {
        Type::TermRef(..) | Type::This(_) | Type::Constant(..) | Type::Str(_) | Type::Skolem(..) => true,
        Type::Sym(_, s) => u.symbol(s).kind.is_term(),
        _ => false,
    }
}
