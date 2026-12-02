// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Self types of classes and the base classes of types (dotty's `givenSelfType`, `baseClasses`).

use super::{Kind, SymbolId, Universe};
use crate::tags::{DEFDEF, OBJECT, SELFDEF, TRAIT, TYPEDEF, VALDEF};
use crate::types::{MAX_STEPS, Type, TypeId};

impl Universe {
    /// The given self type of class `c` (dotty's `givenSelfType`), if it declares one other than
    /// its own type or its object's.
    pub fn given_self_type(&mut self, c: SymbolId) -> Option<TypeId> {
        if let Some(&t) = self.self_types.get(&c) {
            return t;
        }
        let t = self.decode_self_type(c);
        self.self_types.insert(c, t);
        t
    }

    /// Lists the base classes of the classes in the given self type of class `c`: those of `A`
    /// and of `B` for `trait T { this: A & B => }`.
    pub fn self_type_bases(&mut self, c: SymbolId) -> Vec<SymbolId> {
        let Some(self_type) = self.given_self_type(c) else { return Vec::new() };
        let mut todo = vec![self_type];
        let mut out = Vec::new();
        while let Some(t) = todo.pop() {
            if let Type::And(x, y) = *self.ty(t) {
                todo.extend([x, y]);
            } else if let Some(class) = self.class_symbol(t) {
                out.extend(self.linearization(class));
            }
        }
        out
    }

    /// Determines the base classes of `t` in linearization order, of an intersection those of
    /// its right side not in its left side's first (dotty's `AndType.baseClasses`), of a class's
    /// `this` those of its self type, of a refined type or a hidden opaque type those of its parent
    /// or upper bound, of another type those of its widened, dealiased type.
    pub fn base_classes(&mut self, t: TypeId) -> Vec<SymbolId> {
        self.base_classes_within(t, MAX_STEPS)
    }

    fn base_classes_within(&mut self, t: TypeId, steps: u32) -> Vec<SymbolId> {
        let Some(steps) = steps.checked_sub(1) else { return Vec::new() };
        let t = match *self.ty(t) {
            Type::This(c) => self.class_symbol(c).map_or(t, |k| self.self_type(k)),
            Type::Refined(parent, ..) | Type::Rec(_, parent) => {
                return self.base_classes_within(parent, steps);
            }
            _ => t,
        };
        let Type::And(l, r) = *self.ty(t) else {
            if let Some(c) = self.class_symbol(t) {
                return self.linearization(c);
            }
            if let Some(hi) = self.opaque_upper(t) {
                return self.base_classes_within(hi, steps);
            }
            let widened = self.widen(t);
            let underlying = self.dealias(widened);
            return match underlying == t {
                true => Vec::new(),
                false => self.base_classes_within(underlying, steps),
            };
        };
        let (left, right) = (self.base_classes_within(l, steps), self.base_classes_within(r, steps));
        let mut out = Vec::new();
        for c in right {
            if !left.contains(&c) {
                out.push(c);
            } else if !self.symbol(c).flags.has(TRAIT) {
                break;
            }
        }
        out.extend(left);
        out
    }

    fn decode_self_type(&mut self, c: SymbolId) -> Option<TypeId> {
        let t = self.written_self_type(c)?;
        let own = self.symbol(c).flags.has(OBJECT) || self.class_symbol(t) == Some(c);
        (!own).then_some(t)
    }

    /// Reads the self type TASTy writes in class `c`'s template, `given_Foo.type` for an object.
    pub fn written_self_type(&mut self, c: SymbolId) -> Option<TypeId> {
        let (file, typedef) = self.symbol(c).tree.filter(|_| self.symbol(c).kind == Kind::Class)?;
        let (ast, _) = self.file(file);
        let template = *ast.kids(typedef).first()?;
        let selfdef = ast
            .kids(template)
            .iter()
            .copied()
            .take_while(|&k| !matches!(ast.tag(k), DEFDEF | VALDEF | TYPEDEF))
            .find(|&k| ast.tag(k) == SELFDEF)?;
        let tpt = *ast.kids(selfdef).first()?;
        Some(self.type_at(file, tpt))
    }
}
