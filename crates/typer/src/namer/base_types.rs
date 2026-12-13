// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! Base classes that the parents of a class give different type arguments (the base type part of
//! dotty's `checkRealizableBounds`).

use crate::typer::Typer;
use syntax::ast::Span;
use tasty::tags::{ABSTRACT, CONTRAVARIANT, COVARIANT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Checks that the parents of class `cls` give each of its base classes one type: an error at
    /// `name_span` for a concrete class whose parents pass two different classes as an invariant
    /// argument, a fallback for any other difference.
    pub fn check_base_types(&mut self, cls: SymbolId, name_span: Span) {
        let parents = self.u.parents(cls);
        let concrete = !self.u.is_trait(cls) && !self.u.symbol(cls).flags.has(ABSTRACT);
        for base in self.u.linearization(cls) {
            if base == cls || self.u.type_params(base).is_empty() {
                continue;
            }
            let found: Vec<TypeId> = parents.iter().filter_map(|&p| self.u.base_type(p, base)).collect();
            let Some((&first, rest)) = found.split_first() else { continue };
            let mut joined = Some(first);
            for &other in rest {
                match self.same_base_type(base, first, other) {
                    Some(true) => {}
                    Some(false) if concrete => {
                        let (a, b) = (self.u.show_user(first), self.u.show_user(other));
                        let name = self.u.symbol(cls).name.clone();
                        let msg = format!(
                            "class {name} cannot be instantiated since it has conflicting base types {a} and {b}"
                        );
                        self.error_at(name_span, msg);
                        return;
                    }
                    _ => joined = joined.and_then(|j| self.u.joined_base_type(base, j, other)),
                }
            }
            if joined == Some(first) {
                continue;
            }
            let this = self.u.this_type(cls);
            let seen = self.u.base_type(this, base);
            if !self.same_types(joined, seen) {
                return match concrete {
                    true => self.report_unrealizable(cls, name_span),
                    false => {
                        self.unsupported_at(name_span, "parents giving a base class different type arguments")
                    }
                };
            }
        }
    }

    /// Reports at `span` a cycle met computing a base type (dotty's `CyclicReferenceInvolving`):
    /// `abstract class C extends P[E] with Q`, `class E extends C` where merging `C`'s base types
    /// needs `E`'s.
    pub fn report_cyclic_base_type(&mut self, span: Span) {
        let Some(base) = self.u.take_cyclic_base_class() else { return };
        let kind = if self.u.is_trait(base) { "trait" } else { "class" };
        let denot = format!("{kind} {}", self.u.symbol(base).name);
        self.report_cyclic_reference(span, &denot);
    }

    /// Whether `a` and `b` are both types and each conforms to the other.
    fn same_types(&mut self, a: Option<TypeId>, b: Option<TypeId>) -> bool {
        let (Some(a), Some(b)) = (a, b) else { return false };
        a == b || self.u.is_subtype(a, b) && self.u.is_subtype(b, a)
    }

    /// Checks that class `cls` sees each base class with parameters that its superclass extends
    /// as the superclass does: an error at `name_span` if not (dotty's
    /// `checkParameterizedTraitsOK`).
    pub fn check_parameterized_traits(&mut self, cls: SymbolId, name_span: Span) {
        let first = self.u.parents(cls).first().copied().filter(|_| !self.u.is_trait(cls));
        let Some(sup) = first.and_then(|p| self.u.class_symbol(p)) else { return };
        for base in self.u.linearization(cls).into_iter().skip(1) {
            if self.u.type_params(base).is_empty()
                || !self.u.derives_from(sup, base)
                || self.trait_param_getters(base).is_empty()
            {
                continue;
            }
            let kind = if self.u.is_trait(base) { "trait" } else { "class" };
            let base_str = format!("parameterized base {kind} {}", self.u.symbol(base).name);
            let middle_str = format!("superclass {}", self.u.symbol(sup).name);
            if let Some(msg) = self.variant_inheritance_problem(cls, base, sup, &base_str, &middle_str) {
                self.error_at(name_span, msg);
            }
        }
    }

    /// Whether base types `a` and `b` of class `base` are the same, as their dealiased arguments
    /// are, `Some(false)` if an invariant argument is two different classes, `None` if unknown.
    fn same_base_type(&mut self, base: SymbolId, a: TypeId, b: TypeId) -> Option<bool> {
        if a == b {
            return Some(true);
        }
        let (Some(xs), Some(ys)) =
            (self.u.applied(a).map(|(_, xs)| xs.to_vec()), self.u.applied(b).map(|(_, ys)| ys.to_vec()))
        else {
            return None;
        };
        let params = self.u.type_params(base);
        let mut same = true;
        for ((x, y), p) in xs.into_iter().zip(ys).zip(params) {
            let (x, y) = (self.u.dealias(x), self.u.dealias(y));
            if x == y {
                continue;
            }
            let flags = self.u.symbol(p).flags;
            let (cx, cy) = (self.class_ref(x)?, self.class_ref(y)?);
            if flags.has(COVARIANT) || flags.has(CONTRAVARIANT) || cx == cy {
                return None;
            }
            same = false;
        }
        Some(same)
    }

    /// The class that type `t` refers to without arguments.
    fn class_ref(&mut self, t: TypeId) -> Option<SymbolId> {
        let s = match *self.u.ty(t) {
            Type::Sym(_, s) => s,
            Type::TypeRef(..) => self.u.resolve_ref(t)?,
            _ => return None,
        };
        (self.u.symbol(s).kind == Kind::Class).then_some(s)
    }
}
