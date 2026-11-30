// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/transform/ElimErasedValueType.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

mod abstract_members;
mod access;
mod clauses;
mod inherited_conflicts;
mod inherited_pairs;
mod inherited_types;
mod member_overrides;
mod name_clashes;
mod override_kinds;
mod overrides_nothing;
mod overriding_aliases;
mod result_conformance;
mod result_types;

use super::Typer;
use crate::symbols::Syms;
use syntax::ast::Span;
use syntax::ast::flags as f;
use tasty::tags::{ABSTRACT, TRAIT};
use tasty::{Kind, SymbolId, TypeId, Universe};

/// The annotation that marks a member as overriding as `override` does.
const UNCHECKED_OVERRIDE: &str = "scala.annotation.unchecked.uncheckedOverride";

/// The override checks of one class (dotty's `RefChecks.checkAllOverrides` with
/// `checkNoAbstractMembers` and `ElimErasedValueType.checkNoClashes`): refuses the class at its
/// span when two of its methods clash, a member overrides another it may not or without
/// `override` or with weaker access or an incompatible type, an `override` member overrides
/// nothing, it inherits conflicting members, or it is
/// concrete with an abstract member left unimplemented. A class with a macro annotation keeps its
/// last check until the annotations expanded.
pub struct OverrideChecks {
    cls: SymbolId,
    span: Span,
    /// The class's type, as a prefix to see members from.
    site: TypeId,
    /// The base classes of the class, nearest first, without the class.
    bases: Vec<SymbolId>,
}

impl Typer<'_> {
    /// Refuses class `cls`, defined at `span`, if dotty's override checks reject it, as for
    /// `class A { def f = 1 }; class B extends A { def f = 2 }` without `override`.
    pub fn check_overrides(&mut self, cls: SymbolId, span: Span) {
        let site = crate::defn::type_ref(self.u, cls);
        let bases = self.u.linearization(cls).into_iter().skip(1).collect();
        OverrideChecks { cls, span, site, bases }.run(self);
    }

    /// Checks the classes with macro annotations on them or their declarations for unimplemented
    /// members, as dotty's `RefChecks` does after `MacroAnnotations`.
    pub fn check_macro_annotated(&mut self) {
        for checks in std::mem::take(&mut self.macro_annotated) {
            if let Some(what) = checks.unimplemented(self, true) {
                self.unsupported_at(checks.span, what);
            }
        }
    }
}

impl OverrideChecks {
    /// Runs the checks in dotty's order, refusing at the first failing one; a name clash and
    /// inherited conflicts do not stop the later checks.
    fn run(self, t: &mut Typer<'_>) {
        let own = t.u.symbol(self.cls).decls.clone();
        if let Some(what) = self.double_definition(t, &own) {
            return t.unsupported_at(self.span, what);
        }
        if let Some(what) = self.name_clash(t) {
            let unimplemented = if self.is_concrete(t) { self.unimplemented(t, false) } else { None };
            t.unsupported_at(self.span, unimplemented.unwrap_or(what));
        }
        if let Some(what) = self.member_refusal(t, own.clone()) {
            return t.unsupported_at(self.span, what);
        }
        if self.weaker_access(t, &own) {
            return t.unsupported_at(self.span, "override with weaker access");
        }
        if !t.diags.has_errors() && self.incompatible_type(t, &own) {
            return t.unsupported_at(self.span, "override with an incompatible type");
        }
        if self.overrides_nothing(t) {
            return t.unsupported_at(self.span, "member overriding nothing");
        }
        if self.inherited_conflict(t) {
            t.unsupported_at(self.span, "conflicting inherited members");
        }
        let class = t.u.symbol(self.cls);
        if class.flags.has(ABSTRACT) || class.flags.has(TRAIT) {
            return;
        }
        if has_macro_annotation(t.u, self.cls) {
            return match t.macros {
                Some(_) => t.macro_annotated.push(self),
                None => t.unsupported_at(self.span, "macro call"),
            };
        }
        if let Some(what) = self.unimplemented(t, false) {
            t.unsupported_after_prep(self.span, what);
        }
    }

    /// The prefix to match the class's members from: its `this` if it has a self type, whose
    /// members its members' types may name, else the class.
    fn matching_site(&self, t: &mut Typer<'_>) -> TypeId {
        match t.u.given_self_type(self.cls) {
            Some(_) => t.u.intern_type(tasty::Type::This(self.site)),
            None => self.site,
        }
    }

    /// Whether the class is neither abstract, a trait nor annotated by a macro.
    fn is_concrete(&self, t: &mut Typer<'_>) -> bool {
        let class = t.u.symbol(self.cls);
        !class.flags.has(ABSTRACT) && !class.flags.has(TRAIT) && !has_macro_annotation(t.u, self.cls)
    }

    /// Why two methods of `own`, the class's declarations, may not be defined together, if they
    /// may not: they match with the same erasure, or both have default arguments.
    fn double_definition(&self, t: &mut Typer<'_>, own: &[SymbolId]) -> Option<&'static str> {
        let defs: Vec<SymbolId> = own.iter().copied().filter(|&d| t.u.symbol(d).kind == Kind::Def).collect();
        defs.iter().for_each(|&d| t.complete_erased_classes(d));
        for (k, &a) in defs.iter().enumerate() {
            for &b in &defs[..k] {
                if t.u.symbol(a).name != t.u.symbol(b).name {
                    continue;
                }
                if t.is_scala_static(a) == t.is_scala_static(b)
                    && t.same_member(self.site, a, b)
                    && t.u.erased_method(a).0 == t.u.erased_method(b).0
                    && !is_erroneous(t, a)
                    && !is_erroneous(t, b)
                {
                    return Some("double definition");
                }
                if has_default_args(&t.syms, a) && has_default_args(&t.syms, b) {
                    return Some("overloads with default arguments");
                }
            }
        }
        None
    }
}

/// Whether the type of `sym` has an error in it (dotty's `isErroneous`).
pub fn is_erroneous(t: &mut Typer<'_>, sym: SymbolId) -> bool {
    let info = t.u.info(sym);
    t.type_parts(info).into_iter().any(|p| *t.u.ty(p) == tasty::Type::Error)
}

/// Whether method `def` of the unit has a parameter with a default argument.
fn has_default_args(syms: &Syms, def: SymbolId) -> bool {
    let clauses = syms.param_clauses.get(&def);
    clauses.into_iter().flatten().flatten().any(|p| syms.flags.get(p).is_some_and(|fl| fl.is(f::HAS_DEFAULT)))
}

/// The term members of class `c` named `name` that a subclass can override, those of a JDK class
/// of the library as its class file declares them.
fn overridable(u: &mut Universe, c: SymbolId, name: &str) -> Vec<SymbolId> {
    let decls = u.jdk_viewed_decls(c);
    let keep = |&&d: &&SymbolId| {
        let s = u.symbol(d);
        s.name == name && s.is_term_member() && !s.is_private()
    };
    decls.iter().filter(keep).copied().collect()
}

/// Whether `cls` or one of its declarations has a macro annotation.
fn has_macro_annotation(u: &mut Universe, cls: SymbolId) -> bool {
    let base = u.class_ref("scala.annotation.MacroAnnotation");
    let Some(base) = u.class_symbol(base) else {
        return false;
    };
    let mut annotated = u.symbol(cls).decls.clone();
    annotated.push(cls);
    let annotations: Vec<_> = annotated.into_iter().flat_map(|s| u.annotations(s).to_vec()).collect();
    annotations.into_iter().any(|a| u.derives_from(a, base))
}
