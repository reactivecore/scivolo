// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! References to local symbols escaping their scope (dotty's `escapingRefs`).

use super::type_ops::TypeOps;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars, Universe};

/// Checks whether a bound of a type still to be inferred refers to one of some definitions.
type BoundCheck = fn(&mut TypeOps<'_>, TypeId, &[SymbolId]) -> bool;

impl TypeOps<'_> {
    /// Checks whether type `t` mentions one of the definitions `syms` anywhere, also as the prefix
    /// of a selection, as the class of a `classOf` constant or in an annotation's arguments.
    pub fn refers_to(&mut self, t: TypeId, syms: &[SymbolId]) -> bool {
        self.mentions(t, syms, true)
    }

    /// Checks whether type `t` mentions one of the definitions `syms` outside the arguments of
    /// its annotations, which dotty's `existsPart` leaves out.
    pub fn refers_to_unannotated(&mut self, t: TypeId, syms: &[SymbolId]) -> bool {
        self.mentions(t, syms, false)
    }

    fn mentions(&mut self, t: TypeId, syms: &[SymbolId], annotations: bool) -> bool {
        let mut classes = Vec::new();
        let mut is_mention = |u: &Universe, part| match *u.ty(part) {
            Type::Sym(_, s) => syms.contains(&s),
            Type::Constant(tasty::tags::CLASSconst, bits) => {
                classes.push(TypeId(bits as u32));
                false
            }
            _ => false,
        };
        let found = match annotations {
            true => self.u.any_mapped_part(t, &mut is_mention),
            false => self.u.any_part(t, &mut is_mention),
        };
        found || classes.into_iter().any(|c| self.mentions(c, syms, annotations))
    }

    /// Checks whether type `t` mentions one of the definitions `locals` that go out of scope, as
    /// dotty looks for them: a member of an object reached by its full path does not count its
    /// prefix, the class of a `classOf` constant does count (dotty's `namedPartsWith`).
    pub fn escapes(&mut self, t: TypeId, locals: &[SymbolId]) -> bool {
        let mut found = false;
        let mut classes = Vec::new();
        self.u.map_type(t, &mut |u, part| match *u.ty(part) {
            Type::Sym(pre, s) => {
                found |= locals.contains(&s);
                pre.filter(|_| u.is_static_symbol(s)).map(|_| part)
            }
            Type::Constant(tasty::tags::CLASSconst, bits) => {
                classes.push(TypeId(bits as u32));
                None
            }
            _ => None,
        });
        found || classes.into_iter().any(|c| self.escapes(c, locals))
    }

    /// Checks whether a type still to be inferred in `t` is bounded by a type mentioning one of
    /// the definitions `locals` that go out of scope, outside annotations, even after those bounds
    /// are approximated without them; approximating narrows the bounds in the constraint.
    pub fn var_bounds_escape(&mut self, t: TypeId, locals: &[SymbolId]) -> bool {
        let refer =
            |ops: &mut Self| ops.bounds_refer_to(t, locals, false, |o, b, s| o.refers_to_unannotated(b, s));
        refer(self) && (!self.constraint.avoid_in_bounds(self.u, t) || refer(self))
    }

    /// Checks whether a type still to be inferred in `t`, introduced outside the scope of the
    /// definitions `locals`, is bounded by a type mentioning one of them, directly or through the
    /// bounds of other types still to be inferred.
    pub fn var_bounds_refer_to(&mut self, t: TypeId, locals: &[SymbolId]) -> bool {
        self.bounds_refer_to(t, locals, false, |o, b, s| o.refers_to(b, s))
    }

    /// Checks whether a type still to be inferred in `t`, wherever introduced, is bounded by a
    /// type mentioning one of `locals`, also as the type of a value it is bounded by.
    pub fn any_var_bounds_refer_to(&mut self, t: TypeId, locals: &[SymbolId]) -> bool {
        self.bounds_refer_to(t, locals, true, |o, b, s| {
            let widened = o.u.widen(b);
            o.refers_to(b, s) || o.refers_to(widened, s)
        })
    }

    /// Checks whether a type still to be inferred in `t`, wherever introduced, is bounded by a
    /// type mentioning one of `locals`.
    pub fn all_var_bounds_refer_to(&mut self, t: TypeId, locals: &[SymbolId]) -> bool {
        self.bounds_refer_to(t, locals, true, |o, b, s| o.refers_to(b, s))
    }

    /// Checks whether a type still to be inferred in `t`, wherever introduced, is bounded by a
    /// type mentioning one of the local classes among `locals`.
    pub fn var_bounds_refer_to_classes(&mut self, t: TypeId, locals: &[SymbolId]) -> bool {
        let classes: Vec<SymbolId> =
            locals.iter().copied().filter(|&s| self.u.symbol(s).kind == Kind::Class).collect();
        self.bounds_refer_to(t, &classes, true, |o, b, s| o.refers_to(b, s))
    }

    /// `var_bounds_refer_to` with a bound checked by `refers`, for the types introduced inside the
    /// scope too if `all`.
    fn bounds_refer_to(&mut self, t: TypeId, locals: &[SymbolId], all: bool, refers: BoundCheck) -> bool {
        if locals.is_empty() {
            return false;
        }
        let mut seen = Vec::new();
        let mut todo = vec![t];
        while let Some(t) = todo.pop() {
            let mut vars = Vec::new();
            self.u.for_each_part(t, &mut |u, part| vars.extend(u.var(part)));
            for v in vars {
                if seen.contains(&v) || self.constraint.instance(v).is_some() {
                    continue;
                }
                seen.push(v);
                let inner = !all && locals.iter().all(|&s| self.constraint.made_after(v, s));
                let (lo, hi) = self.constraint.bounds(v);
                let (lo, hi) = (self.zonk(lo), self.zonk(hi));
                if !inner && (refers(self, lo, locals) || refers(self, hi, locals)) {
                    return true;
                }
                todo.extend([lo, hi]);
            }
        }
        false
    }
}
