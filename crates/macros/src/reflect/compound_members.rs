// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The type members of the types a type symbol stands for: of classes, intersections and
//! unions, with the order of their base classes.

use super::Fallible;
use crate::host::Host;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Host {
    /// The type members of type `t`: those of the classes it stands for, of two members of a
    /// name the one dotty's `Denotation.meet` keeps.
    pub fn members_of_type(&mut self, t: TypeId) -> Fallible<Vec<SymbolId>> {
        let pre = self.reflect().base_classes(t, Vec::new())?;
        let mut found: Vec<SymbolId> = Vec::new();
        for c in self.classes_of(t)? {
            for x in self.class_members(c, |k| k.is_type(), None)? {
                let name = &self.u.symbol(x).name;
                match found.iter().position(|&f| self.u.symbol(f).name == *name) {
                    Some(k) if self.sym_score(found[k], x, &pre) < 0 => found[k] = x,
                    Some(_) => {}
                    None => found.push(x),
                }
            }
        }
        Ok(found)
    }

    /// The classes whose intersection `t` stands for, a union by its join (dotty's
    /// `orDominator`).
    fn classes_of(&mut self, t: TypeId) -> Fallible<Vec<SymbolId>> {
        let t = self.reflect().without_proxies(t);
        Ok(match *self.u.ty(t) {
            Type::Refined(parent, ..) => self.classes_of(parent)?,
            Type::And(a, b) => {
                let mut out = self.classes_of(a)?;
                out.extend(self.classes_of(b)?);
                out
            }
            Type::Or(..) => {
                let mut dominators: Vec<SymbolId> = Vec::new();
                for c in self.or_base_classes(t)? {
                    if !dominators.iter().any(|&d| self.u.derives_from(d, c)) {
                        dominators.insert(0, c);
                    }
                }
                dominators
            }
            _ => self.reflect().sole_class(t).into_iter().collect(),
        })
    }

    /// The base classes both sides of union `t` share, in the order of its left side's.
    fn or_base_classes(&mut self, t: TypeId) -> Fallible<Vec<SymbolId>> {
        let t = self.reflect().without_proxies(t);
        let Type::Or(a, b, _) = *self.u.ty(t) else { return self.reflect().base_classes(t, Vec::new()) };
        let right = self.or_base_classes(b)?;
        Ok(self.or_base_classes(a)?.into_iter().filter(|c| right.contains(c)).collect())
    }

    /// Scores members `a` and `b` of a name, positive to keep `a`, negative to keep `b` (dotty's
    /// `symScore`): the concrete one, else the one whose owner derives from the other's or comes
    /// first in `pre`.
    pub fn sym_score(&mut self, a: SymbolId, b: SymbolId, pre: &[SymbolId]) -> i32 {
        let (da, db) = (self.is_abstract_type(a), self.is_abstract_type(b));
        if da != db {
            return if da { -1 } else { 1 };
        }
        let (Some(oa), Some(ob)) = (self.u.symbol(a).owner, self.u.symbol(b).owner) else { return 0 };
        if oa == ob {
            0
        } else if self.u.derives_from(oa, ob) {
            1
        } else if self.u.derives_from(ob, oa) {
            -1
        } else {
            match pre.iter().find(|&&c| c == oa || c == ob) {
                Some(&c) if c == oa => 1,
                Some(_) => -1,
                None => 0,
            }
        }
    }

    /// Whether type member `s` is a type parameter or abstract (dotty's `Deferred`).
    fn is_abstract_type(&mut self, s: SymbolId) -> bool {
        self.u.symbol(s).kind == Kind::TypeParam || self.is_deferred(s)
    }

    /// The classes of type `t` and their parents in the order of dotty's `sortedParents`: of an
    /// intersection those of either side, of a union those of both.
    pub fn type_sorted_parents(&mut self, t: TypeId, order: &mut Vec<SymbolId>) {
        let t = self.reflect().without_proxies(t);
        match *self.u.ty(t) {
            Type::Refined(parent, ..) => self.type_sorted_parents(parent, order),
            Type::And(a, b) => {
                self.type_sorted_parents(a, order);
                self.type_sorted_parents(b, order);
            }
            Type::Or(a, b, _) => {
                let (mut x, mut y) = (Vec::new(), Vec::new());
                self.type_sorted_parents(a, &mut x);
                self.type_sorted_parents(b, &mut y);
                for c in x {
                    if y.contains(&c) && !order.contains(&c) {
                        order.push(c);
                    }
                }
            }
            _ => {
                if let Some(c) = self.reflect().sole_class(t) {
                    self.sorted_parents(c, order);
                }
            }
        }
    }
}
