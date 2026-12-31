// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The parent type a function value of a single abstract method type gets (dotty's
//! `SAMType.samParent`).

use super::Typer;
use super::sams::SamBase;
use tasty::{SymbolId, Type, TypeId, Universe};

impl Typer<'_> {
    /// Determines the declared parameter and result types of the single abstract method of `t`,
    /// of `n` parameters, where `t` refines the method's class by members its base type of the
    /// class lacks, as `Function0[Int]{ def foo(): Int }`: dotty's `SAMType` takes them as seen
    /// from the `NoType` its `samParent` gives, `R` for the result of `() => 42`.
    pub fn unrelated_sam_parts(&mut self, t: TypeId, n: usize) -> Option<(Vec<TypeId>, TypeId)> {
        let sam = self.sam_shape(t, n).ok()?.filter(|sam| !sam.fits)?;
        Some((sam.params, sam.result))
    }

    /// Determines the type a function value of the refined type `base` describes gets, its parent
    /// with the alias refinements, and whether that conforms to the type, constraining type
    /// variables; it does not where it lacks a refinement, as `u` of `S { def u: Int }` (dotty's
    /// `samParent`).
    pub fn refined_sam_parent(&mut self, base: &SamBase) -> (TypeId, bool) {
        let &SamBase { dealiased, unrefined, parent, .. } = base;
        let parent = self.with_alias_refinements(parent, dealiased, unrefined);
        (parent, unrefined == dealiased || self.conforms(parent, dealiased))
    }

    /// Adds to `parent`, the base type of a single abstract method's class, the aliases among the
    /// refinements of `refined` over `unrefined` that name a member of it, as `type Q = Int` of
    /// `S { type Q = Int }` where `S` declares `Q` (`withRefinements` of dotty's `samParent`).
    fn with_alias_refinements(&mut self, parent: TypeId, refined: TypeId, unrefined: TypeId) -> TypeId {
        let refined = self.u.dealias(refined);
        if refined == unrefined {
            return parent;
        }
        let Type::Refined(outer, name, info) = *self.u.ty(refined) else { return parent };
        let member = self.u.name(name).to_owned();
        if !matches!(self.u.ty(info), Type::Alias(_)) || self.type_members(parent, &member).is_empty() {
            return parent;
        }
        let outer = self.with_alias_refinements(parent, outer, unrefined);
        self.u.intern_type(Type::Refined(outer, name, info))
    }

    /// Strips the refinements of `tpe`, those behind aliases between them too, as of
    /// `type T = S { type Q = Int }` in `T { type P = Int }`.
    pub fn without_aliased_refinements(&mut self, tpe: TypeId) -> TypeId {
        let mut tpe = self.u.dealias(tpe);
        while let Type::Refined(parent, ..) = *self.u.ty(tpe) {
            tpe = self.u.dealias(parent);
        }
        tpe
    }

    /// Simplifies an expected type that is an intersection of which one operand conforms to the
    /// other to that operand, as `S & M` with `trait M extends S` to `M` (dotty's `simplified`); a
    /// parameter type compared with an argument's in overload resolution is not simplified.
    pub fn narrower_operand(&mut self, tpe: TypeId) -> TypeId {
        let dealiased = self.u.dealias(tpe);
        let Type::And(a, b) = *self.u.ty(dealiased) else { return tpe };
        match (self.conforms(a, b), self.conforms(b, a)) {
            (true, _) => self.narrower_operand(a),
            (_, true) => self.narrower_operand(b),
            _ => tpe,
        }
    }

    /// Replaces the wildcard arguments of `parent`, an application of class `c`, by their lower
    /// bound where the type parameter occurs only contravariantly in the type of `method`, by
    /// their upper bound otherwise and where `method` is inherited (dotty's `samParent`).
    pub fn without_wildcard_args(&mut self, parent: TypeId, c: SymbolId, method: SymbolId) -> TypeId {
        let Some((tycon, args)) = self.u.applied(parent).map(|(tycon, args)| (tycon, args.to_vec())) else {
            return parent;
        };
        if !args.iter().any(|&a| self.u.bounds(a).is_some()) {
            return parent;
        }
        let declared = self.u.symbol(method).owner == Some(c);
        let tparams = self.u.type_params(c);
        let info = self.u.info(method);
        let mut new_args = Vec::new();
        for (i, &a) in args.iter().enumerate() {
            let Some((lo, hi)) = self.u.bounds(a) else {
                new_args.push(a);
                continue;
            };
            let mut seen = (false, false);
            if let Some(&p) = tparams.get(i).filter(|_| declared) {
                occurrences(self.u, info, p, 1, &mut seen);
            }
            new_args.push(if seen == (false, true) { lo } else { hi });
        }
        self.u.intern_applied(tycon, &new_args)
    }
}

/// Records in `seen` whether type parameter `p` occurs in `t` at variance `v` covariantly and
/// whether contravariantly, an invariant occurrence as both.
fn occurrences(u: &mut Universe, t: TypeId, p: SymbolId, v: i8, seen: &mut (bool, bool)) {
    if u.sym_of(t) == Some(p) {
        seen.0 |= v >= 0;
        seen.1 |= v <= 0;
        return;
    }
    u.fold_over(t, v, &mut |u, part, v| occurrences(u, part, p, v, seen));
}
