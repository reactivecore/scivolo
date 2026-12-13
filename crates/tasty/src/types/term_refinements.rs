// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The term members refinements give a path's type (dotty's `goRefined`).

use super::{Binder, NameId, Type, TypeId};
use crate::Universe;

/// How many steps finding a refinement takes at most.
const MAX_STEPS: u32 = 64;

/// A search for the refinements of term member `name` of `prefix`.
struct Search {
    prefix: TypeId,
    name: NameId,
    /// The types already replaced by what they stand for or their upper bounds, each once, as `A` with
    /// `A <: A & { def a: Int }`; `None` if upper bounds are not searched.
    bounded: Option<Vec<TypeId>>,
}

impl Universe {
    /// The info a refinement of `prefix`'s widened type gives term member `name`.
    pub fn term_refinement_named(&mut self, prefix: TypeId, name: NameId) -> Option<TypeId> {
        let t = self.widen(prefix);
        self.term_refinement_in(t, &mut Search { prefix, name, bounded: None }, Vec::new())
    }

    /// Finds the info a refinement gives term member `name` of `prefix`: one of `prefix`'s widened
    /// type or of the upper bounds of the abstract types it is or intersects, as `isDefined` of
    /// `t: T` or `t: T & A` with `T <: U` and `U <: AnyRef { def isDefined: Boolean }`; the bound's
    /// recursive `this` is `prefix`: `=> t.A` for `a` of `t: T` with
    /// `T <: AnyRef { type A; def a: A }`.
    pub fn refinement_or_bound_named(&mut self, prefix: TypeId, name: NameId) -> Option<TypeId> {
        self.remembered_refinement(prefix, (name, false), |u| {
            let t = u.widen(prefix);
            let mut search = Search { prefix, name, bounded: Some(Vec::new()) };
            let found = u.term_refinement_in(t, &mut search, Vec::new());
            found.or_else(|| u.term_refinement_named(prefix, name))
        })
    }

    /// The info a refinement of `t`, a part of the widened type of `search`'s prefix inside
    /// recursive types `recs`, gives the term member searched; of both sides of an intersection,
    /// their infos intersected, a by-name one widened if the other is not, unless one is a
    /// method's (dotty's `infoMeet`).
    fn term_refinement_in(
        &mut self,
        mut t: TypeId,
        search: &mut Search,
        mut recs: Vec<Binder>,
    ) -> Option<TypeId> {
        for _ in 0..MAX_STEPS {
            match *self.ty(t) {
                Type::Refined(_, n, info)
                    if n == search.name && !matches!(self.ty(info), Type::Alias(_) | Type::Bounds(..)) =>
                {
                    return Some(self.rec_this_replaced(info, &recs, search.prefix));
                }
                Type::Rec(b, p) => {
                    recs.push(b);
                    t = p;
                }
                Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Flexible(p) => t = p,
                Type::And(a, b) => {
                    let a = self.term_refinement_in(a, search, recs.clone());
                    let b = self.term_refinement_in(b, search, recs);
                    let (Some(a), Some(b)) = (a, b) else { return a.or(b) };
                    let method =
                        |u: &Self, x: TypeId| matches!(u.ty(x), Type::Method { .. } | Type::Poly { .. });
                    return match (*self.ty(a), *self.ty(b)) {
                        _ if a == b => Some(a),
                        _ if method(self, a) || method(self, b) => None,
                        (Type::ByName(_), Type::ByName(_)) => Some(self.glb(a, b)),
                        (Type::ByName(x), _) => Some(self.glb(x, b)),
                        (_, Type::ByName(y)) => Some(self.glb(a, y)),
                        _ => Some(self.glb(a, b)),
                    };
                }
                _ => match &mut search.bounded {
                    Some(bounded) if bounded.contains(&t) => return None,
                    Some(bounded) => {
                        bounded.push(t);
                        t = self.upper_step(t)?;
                    }
                    None => match self.dealias(t) {
                        d if d != t => t = d,
                        _ => return None,
                    },
                },
            }
        }
        None
    }
}
