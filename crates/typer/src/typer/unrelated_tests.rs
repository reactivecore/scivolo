// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! The unreachable-case error of a pattern's type test that can never succeed (dotty's
//! `TypeTestsCasts.checkSensical`).

use super::reachability::unreachable_case;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use syntax::source::Offset;
use tasty::defn::{PAIR, PrimitiveClass};
use tasty::{Erased, SymbolId, Type, TypeId};

/// The classes whose type tests erasure makes runtime calls, which it does not check.
const TUPLE_TESTS: [&str; 3] = ["scala.Tuple", "scala.NonEmptyTuple", PAIR];

impl Typer<'_> {
    /// Reports dotty's unreachable-case error at `at` if a pattern's test of a value of type `pt`
    /// for `tpe` can never succeed: every class the value may have and the tested class are
    /// unrelated, as `case x: B` on an `A` of an unrelated class `B`, `case Some(_)` on `None` or
    /// `case (a, b, c)` on a pair. Tests of unions, singletons, tuples, arrays, `Null`, `Nothing`,
    /// `Singleton` and abstract or opaque types are not checked, nor classes a value might be a
    /// subclass of at runtime; neither are inline matches and code in inline methods, whose
    /// expansions dotty does not flag, in context `ctx`. Reports a test for `Singleton`, `Null` or
    /// `Nothing` instead, as erasure does.
    pub fn check_reachable_type_test(&mut self, pt: Pt, tpe: TypeId, at: Offset, ctx: Ctx) {
        let Pt::Type(p) = pt else { return };
        if ctx.mode.is(Mode::INLINE_CASE) || self.enclosing_inline(ctx.owner).is_some() {
            return;
        }
        if self.check_untestable_pattern(tpe, at, ctx) {
            return;
        }
        if !self.is_sensical_test(p, tpe) {
            self.late.erasure.error_at(at, at, at, unreachable_case());
        }
    }

    /// Whether a value of type `x` can be of type `test` (dotty's `transformTypeTest`); an
    /// intersection by each of its operands.
    fn is_sensical_test(&mut self, x: TypeId, test: TypeId) -> bool {
        let x = self.u.widen(x);
        if self.u.is_subtype(x, test) || self.boxed_type(x).is_some_and(|b| self.u.is_subtype(b, test)) {
            return true;
        }
        let test = self.dealiased(test);
        match *self.u.ty(test) {
            Type::And(a, b) => return self.is_sensical_test(x, a) && self.is_sensical_test(x, b),
            Type::Or(..) | Type::Refined(..) | Type::Rec(..) => return true,
            _ => {}
        }
        if self.u.widen(test) != test || self.is_abstract_type(test) || self.is_opaque_ref(test) {
            return true;
        }
        let tuple_test =
            self.u.class_symbol(test).is_some_and(|c| TUPLE_TESTS.contains(&self.u.full_name(c).as_str()));
        let Some(test_class) = self.effective_class(test).filter(|_| !tuple_test) else { return true };
        let b = self.u.defn();
        let untestable = [b.nothing, b.null, b.singleton].contains(&test_class);
        if untestable || self.defn.array(self.u).ok() == Some(test_class) {
            return true;
        }
        let found = self.tested_classes(x);
        self.is_sensical_class_test(&found, test_class, test_class)
    }

    /// Whether one of the classes `found` can be `test`, or its box `test` of unboxed `unboxed`
    /// (dotty's `transformIsInstanceOf`); `None` stands for a type without one class.
    fn is_sensical_class_test(
        &mut self,
        found: &[Option<SymbolId>],
        test: SymbolId,
        unboxed: SymbolId,
    ) -> bool {
        if !found.iter().any(|&f| self.is_sensical_class(f, test, unboxed)) {
            return false;
        }
        if !self.u.is_primitive_value_class(test) {
            return true;
        }
        if let [Some(f)] = *found
            && self.u.is_primitive_value_class(f)
        {
            return true;
        }
        let Some(boxed) = self.boxed_class(test) else { return true };
        self.is_sensical_class_test(found, boxed, test)
    }

    /// Whether a value of class `found` can be of class `test` (dotty's `checkSensical`): it is
    /// not checkable, it derives from `test`, or it is not final and related to `test` or
    /// `unboxed`.
    fn is_sensical_class(&mut self, found: Option<SymbolId>, test: SymbolId, unboxed: SymbolId) -> bool {
        let Some(found) = found else { return true };
        if !self.is_checkable(found, test) || self.u.derives_from(found, test) {
            return true;
        }
        let (test_final, test_trait) = (self.u.is_class_final_as_in_jdk(test), self.u.is_trait(test));
        let unrelated = !self.u.derives_from(test, found)
            && !self.u.derives_from(unboxed, found)
            && (test_final || !test_trait && !self.u.is_trait(found));
        !self.u.is_class_final_as_in_jdk(found) && !unrelated
    }

    /// Whether the classes `found` and `test` allow a check that a test always fails (dotty's
    /// `isCheckable`).
    fn is_checkable(&mut self, found: SymbolId, test: SymbolId) -> bool {
        let serializable = self.defn.java_serializable(self.u).ok();
        self.u.is_class(found)
            && self.u.is_class(test)
            && self.u.is_primitive_value_class(test) == self.u.is_primitive_value_class(found)
            && !self.is_derived_value_class(found)
            && !self.is_derived_value_class(test)
            && Some(test) != serializable
            && !self.might_be_subtype_at_runtime(found, test)
    }

    /// Whether a value of class `c` may be of unrelated class `sup` at runtime: on Scala.js, where
    /// both are numeric value classes or their boxes (dotty's `typeMightBeSubtypeAtRuntime`).
    fn might_be_subtype_at_runtime(&mut self, c: SymbolId, sup: SymbolId) -> bool {
        self.u.modes.scala_js && self.is_numeric_class(c) && self.is_numeric_class(sup)
    }

    /// Whether `c` is a numeric value class, `Char` included, or the class boxing one.
    fn is_numeric_class(&mut self, c: SymbolId) -> bool {
        let name = self.u.full_name(c);
        let p = PrimitiveClass::of_full_name(&name).or_else(|| PrimitiveClass::of_boxed(&name));
        p.is_some_and(|p| *p != PrimitiveClass::BOOLEAN)
    }

    /// The classes a value of type `x` may have (dotty's `foundClasses`): each operand of a
    /// union, each combination of an intersection's operands' classes.
    fn tested_classes(&mut self, x: TypeId) -> Vec<Option<SymbolId>> {
        let x = self.dealiased(x);
        match *self.u.ty(x) {
            Type::Or(a, b, _) => {
                let mut found = self.tested_classes(a);
                found.extend(self.tested_classes(b));
                found
            }
            Type::And(a, b) => {
                let (left, right) = (self.tested_classes(a), self.tested_classes(b));
                let pairs = left.iter().flat_map(|&l| right.iter().map(move |&r| (l, r)));
                pairs.collect::<Vec<_>>().into_iter().map(|(l, r)| self.and_class(l, r)).collect()
            }
            _ => vec![self.effective_class(x)],
        }
    }

    /// The class of an intersection of classes `l` and `r`: the one deriving from the other.
    fn and_class(&mut self, l: Option<SymbolId>, r: Option<SymbolId>) -> Option<SymbolId> {
        let (l, r) = (l?, r?);
        if self.u.derives_from(l, r) { Some(l) } else { self.u.derives_from(r, l).then_some(r) }
    }

    /// The class a type test for `t` tests (dotty's `effectiveClass`): `Any` for `AnyVal`, that of
    /// the underlying type for a singleton, that of its erasure for a `*:` type: `TupleN` up to
    /// 22 elements, `TupleXXL` above, `Product` for an unknown number.
    fn effective_class(&mut self, t: TypeId) -> Option<SymbolId> {
        let t = self.u.widen(t);
        let c = self.u.class_symbol(t)?;
        if self.u.full_name(c) == PAIR {
            let Erased::Class(name) = self.u.erase(t) else { return Some(c) };
            return self.resolve_full_name(&name, true);
        }
        if Some(c) == self.u.defn().any_val { Some(self.u.defn().any) } else { Some(c) }
    }

    /// The class boxing the values of primitive value class `c`.
    fn boxed_class(&mut self, c: SymbolId) -> Option<SymbolId> {
        let boxed = self.u.boxed_class_name(c)?;
        self.resolve_full_name(&boxed, true)
    }

    /// The type boxing the values of `t` if it is a primitive value type.
    fn boxed_type(&mut self, t: TypeId) -> Option<TypeId> {
        let c = self.u.class_symbol(t).filter(|&c| self.u.is_primitive_value_class(c))?;
        let boxed = self.boxed_class(c)?;
        Some(crate::defn::type_ref(self.u, boxed))
    }
}
