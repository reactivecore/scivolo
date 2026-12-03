// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! The unreachable-case error of a pattern's type test that can never succeed (dotty's
//! `TypeTestsCasts.checkSensical`).

use super::reachability::unreachable_case;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::defn::BOXED;
use syntax::ast::{NodeId, Span, Tree};
use syntax::source::Offset;
use tasty::{PRIMITIVE_VALUE_CLASSES, SymbolId, Type, TypeId};

/// The classes whose type tests erasure makes runtime calls, which it does not check.
const TUPLE_TESTS: [&str; 3] = ["scala.Tuple", "scala.NonEmptyTuple", "scala.*:"];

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
        if let Some(c) = self.untestable_class(tpe) {
            let msg = format!("{} cannot be used in runtime type tests", self.syms.described(self.u, c));
            return self.erasure_diags.error_at(at, at, at, msg);
        }
        if !self.is_sensical_test(p, tpe) {
            self.erasure_diags.error_at(at, at, at, unreachable_case());
        }
    }

    /// Records the start of bind `id` for the typed pattern its body `body` is or binds through
    /// further binds and parentheses, unless an enclosing bind recorded it (dotty's `swapBind`).
    pub fn record_typed_pattern_start(&mut self, id: NodeId, mut body: NodeId) {
        while let Tree::Bind { body: inner, .. } | Tree::Parens { t: inner } = *self.ast.tree(body) {
            body = inner;
        }
        let recorded = self.typed_pattern_start.is_some_and(|(p, _)| p == body);
        if matches!(self.ast.tree(body), Tree::Typed { .. }) && !recorded {
            self.typed_pattern_start = Some((body, self.ast.span(id).start()));
        }
    }

    /// Moves the bind start recorded for typed pattern `from` to `to`, its rewrite.
    pub fn move_typed_pattern_start(&mut self, from: NodeId, to: NodeId) {
        if let Some((p, start)) = self.typed_pattern_start
            && p == from
        {
            self.typed_pattern_start = Some((to, start));
        }
    }

    /// Determines where the type test of typed pattern `id` is reported: from the start of the
    /// bind recorded for it, else of its own, to its end, pointing at the start.
    pub fn typed_pattern_span(&self, id: NodeId) -> Span {
        let span = self.ast.span(id);
        let start = match self.typed_pattern_start {
            Some((p, start)) if p == id => start,
            _ => span.start(),
        };
        Span::new(start, span.end(), start)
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
        let Some(test_class) = self.effective_class(test) else { return true };
        let name = self.u.full_name(test_class);
        let b = self.u.defn();
        let untestable = [b.nothing, b.null, b.singleton].contains(&test_class);
        if untestable
            || TUPLE_TESTS.contains(&name.as_str())
            || self.defn.array(self.u).ok() == Some(test_class)
        {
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
        if !is_primitive(self, test) {
            return true;
        }
        if let [Some(f)] = *found
            && is_primitive(self, f)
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
        let (test_final, test_trait) = (self.is_class_final_as_in_jdk(test), self.u.is_trait(test));
        let unrelated = !self.u.derives_from(test, found)
            && !self.u.derives_from(unboxed, found)
            && (test_final || !test_trait && !self.u.is_trait(found));
        !self.is_class_final_as_in_jdk(found) && !unrelated
    }

    /// Whether the classes `found` and `test` allow a check that a test always fails (dotty's
    /// `isCheckable`).
    fn is_checkable(&mut self, found: SymbolId, test: SymbolId) -> bool {
        let serializable = self.defn.java_serializable(self.u).ok();
        self.u.is_class(found)
            && self.u.is_class(test)
            && is_primitive(self, test) == is_primitive(self, found)
            && !self.is_derived_value_class(found)
            && !self.is_derived_value_class(test)
            && Some(test) != serializable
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
    /// the underlying type for a singleton.
    fn effective_class(&mut self, t: TypeId) -> Option<SymbolId> {
        let t = self.u.widen(t);
        let c = self.u.class_symbol(t)?;
        if Some(c) == self.u.defn().any_val { Some(self.u.defn().any) } else { Some(c) }
    }

    /// The class boxing the values of primitive value class `c`.
    fn boxed_class(&mut self, c: SymbolId) -> Option<SymbolId> {
        let name = self.u.full_name(c);
        let (_, boxed) = BOXED.iter().find(|(p, _)| *p == name)?;
        self.resolve_full_name(boxed, true)
    }

    /// The type boxing the values of `t` if it is a primitive value type.
    fn boxed_type(&mut self, t: TypeId) -> Option<TypeId> {
        let c = self.u.class_symbol(t).filter(|&c| is_primitive(self, c))?;
        let boxed = self.boxed_class(c)?;
        Some(crate::defn::type_ref(self.u, boxed))
    }
}

/// Whether `c` is a primitive value class (dotty's `isPrimitiveValueClass`).
fn is_primitive(t: &Typer<'_>, c: SymbolId) -> bool {
    PRIMITIVE_VALUE_CLASSES.contains(&t.u.full_name(c).as_str())
}
