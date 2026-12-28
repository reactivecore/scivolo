// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

use super::{Fallible, unsupported};
use crate::host::Host;
use tasty::tags::PRIVATE;
use tasty::{SymbolId, Type, TypeId};

/// How many types `receiver_classes` looks through.
const MAX_STEPS: u32 = 64;

impl Host {
    /// Determines the member that `Select(qual, s)` refers to on a receiver of type `prefix`
    /// (dotty's `NamedType.computeDenot`): the member of `prefix` named as `s`, of several the one
    /// that matches `s`, as `get` of `trait A` for the `get` a macro makes in a subclass of `A` and
    /// selects on an `A`. A constructor, a member of a static object, of no class or of the class whose
    /// `this` the receiver is stays `s`. Where the lookup gives no single member, `s` stays if the
    /// receiver's class has it, else the selection is refused.
    pub fn member_on_receiver(&mut self, prefix: TypeId, s: SymbolId) -> Fallible<SymbolId> {
        let Some(owner) = self.u.symbol(s).owner.filter(|&o| self.u.is_class(o)) else { return Ok(s) };
        let this = match *self.u.ty(prefix) {
            Type::This(c) => self.u.class_symbol(c),
            _ => None,
        };
        if this == Some(owner)
            || !self.u.symbol(s).kind.is_term()
            || self.u.is_constructor(s)
            || self.u.is_static_owner(owner)
        {
            return Ok(s);
        }

        let name = self.u.symbol(s).name.clone();
        let private = self.u.symbol(s).flags.has(PRIVATE);
        let mut found = self.denoted_terms(prefix, &name, private).unwrap_or_default();
        if found.contains(&s) {
            return Ok(s);
        }
        if found.len() > 1 {
            found.retain(|&m| self.same_member(prefix, s, m));
        }

        match found[..] {
            [m] => Ok(m),
            _ if self.has_base_class(prefix, owner) => Ok(s),
            _ => unsupported("a selection of a member that its receiver lacks"),
        }
    }

    /// Finds the term members named `name` of `tpe`, inherited overloads included, as
    /// `andThen(Lens)` beside `andThen(Iso)` of a subclass (dotty's `Type.member`): those of the
    /// classes `receiver_classes` gives, of two that match the one dotty's `Denotation.meet` keeps,
    /// as `get` of `B` for `A & B` whose sides both declare it. Private ones only if `private`.
    pub fn denoted_terms(&mut self, tpe: TypeId, name: &str, private: bool) -> Fallible<Vec<SymbolId>> {
        let of_class = |host: &mut Host, c| match private {
            true => host.members_by_name(c, name, false),
            false => host.non_private_terms(c, name),
        };
        self.known_parts(tpe)?;
        let classes = self.receiver_classes(tpe, MAX_STEPS);
        classes.iter().try_for_each(|&c| self.known(c))?;
        if let [c] = classes[..] {
            return of_class(self, c);
        }

        let pre = self.u.base_classes(tpe);
        let mut found: Vec<SymbolId> = Vec::new();
        for c in classes {
            for m in of_class(self, c)? {
                match found.iter().position(|&f| f == m || self.same_member(tpe, f, m)) {
                    Some(k) if self.sym_score(found[k], m, &pre) < 0 => found[k] = m,
                    Some(_) => {}
                    None => found.push(m),
                }
            }
        }
        Ok(found)
    }

    /// Lists the terms named `name` that are not private of each class whose members `tpe` has, if
    /// there are several, as for `A & B`.
    pub fn met_terms(&mut self, tpe: TypeId, name: &str) -> Fallible<Vec<SymbolId>> {
        let classes = self.receiver_classes(tpe, MAX_STEPS);
        if classes.len() < 2 {
            return Ok(Vec::new());
        }
        let mut terms = Vec::new();
        for c in classes {
            terms.extend(self.non_private_terms(c, name)?);
        }
        Ok(terms)
    }

    /// Lists the classes whose members type `t` has: the class of a value, alias, refinement or
    /// opaque type seen inside its object, those of the upper bound of an abstract type, of both
    /// sides of an intersection, of a union's join and of a match type's reduction or bound.
    fn receiver_classes(&mut self, t: TypeId, steps: u32) -> Vec<SymbolId> {
        let Some(steps) = steps.checked_sub(1) else { return Vec::new() };
        let widened = self.u.widen(t);
        let t = self.u.dealias(widened);
        let under = match *self.u.ty(t) {
            Type::And(a, b) => {
                let mut classes = self.receiver_classes(a, steps);
                for c in self.receiver_classes(b, steps) {
                    if !classes.contains(&c) {
                        classes.push(c);
                    }
                }
                return classes;
            }
            Type::Or(..) => self.u.join(t).filter(|&joined| joined != t),
            Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Flexible(p) | Type::Rec(_, p) => Some(p),
            Type::Match { bound, .. } => Some(self.u.try_normalize(t).unwrap_or(bound)),
            _ => self.u.opaque_upper(t).or_else(|| self.u.abstract_upper(t)),
        };

        match under {
            Some(under) if under != t => self.receiver_classes(under, steps),
            _ => self.u.class_symbol(t).filter(|&c| self.u.is_class(c)).into_iter().collect(),
        }
    }

    /// Whether the class of type `t`, widened and dealiased, derives from `base`.
    fn has_base_class(&mut self, t: TypeId, base: SymbolId) -> bool {
        let widened = self.u.widen(t);
        let dealiased = self.u.dealias(widened);
        self.u.base_classes(dealiased).contains(&base)
    }
}
