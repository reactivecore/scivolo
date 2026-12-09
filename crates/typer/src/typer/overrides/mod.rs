// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/transform/ElimErasedValueType.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

mod abstract_members;
mod access;
mod bridge_clashes;
pub(super) mod clauses;
mod double_definitions;
mod inherited_clashes;
mod inherited_conflicts;
mod inherited_overrides;
mod inherited_pairs;
mod inherited_types;
mod member_overrides;
mod mirror_overrides;
mod name_clashes;
mod override_kinds;
mod overrides_nothing;
mod overriding_aliases;
mod private_overrides;
mod result_conformance;
mod result_types;
mod type_overrides;
mod unroll_clashes;
mod val_params;

use super::Typer;
use syntax::ast::Span;
use tasty::tags::{ABSTRACT, TRAIT};
use tasty::{Kind, SymbolId, TypeId, Universe};

/// The annotation that marks a member as overriding as `override` does.
const UNCHECKED_OVERRIDE: &str = "scala.annotation.unchecked.uncheckedOverride";

/// The override checks of one class (dotty's `RefChecks.checkAllOverrides` with
/// `checkNoAbstractMembers` and `ElimErasedValueType.checkNoClashes`, and
/// `Checking.checkNoDoubleDeclaration` and `RefChecks.checkNoPrivateOverrides`): reports two
/// methods that match, a private member matching an inherited one, a class or opaque type alias
/// overridden, a member overriding a final one, by accident or differing in being an extension
/// method or in its `@experimental`, `@publicInBinary` or `@preview` mark, with weaker access or
/// a `val` parameter, a bridge clashing with its member (`Bridges`), and inherited members in
/// conflict or with incompatible types as dotty does;
/// and refuses the class at its span when two of its methods clash otherwise, a member overrides
/// another it may not or without `override` or with an incompatible type, an
/// `override` member overrides nothing, it inherits conflicting members, or it is concrete with
/// an abstract member left unimplemented. A class with a macro annotation keeps its
/// last check until the annotations expanded; the check of `val` parameters waits until all
/// classes were typed.
#[derive(Clone)]
pub struct OverrideChecks {
    cls: SymbolId,
    span: Span,
    /// The class's type, as a prefix to see members from.
    site: TypeId,
    /// The base classes of the class, nearest first, without the class.
    bases: Vec<SymbolId>,
}

/// The override checks of the classes typed so far that wait for later facts.
#[derive(Default)]
pub struct WaitingChecks {
    /// Those of the classes with macro annotations, which check for unimplemented members once
    /// the annotations expanded.
    macro_annotated: Vec<OverrideChecks>,
    /// Those whose check of members overriding `val` parameters waits until the superclass
    /// parameters each class passes on are known.
    pub val_params: Vec<OverrideChecks>,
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
        for checks in std::mem::take(&mut self.waiting_overrides.macro_annotated) {
            if let Some(what) = checks.unimplemented(self, true) {
                self.unsupported_at(checks.span, what);
            }
        }
    }
}

impl OverrideChecks {
    /// Runs the checks in dotty's order, refusing at the first failing one; methods that match
    /// end the checks with their errors, as dotty's typer errors end before `RefChecks`; a name
    /// clash and inherited conflicts do not stop the later checks.
    fn run(self, t: &mut Typer<'_>) {
        let own = t.u.symbol(self.cls).decls.clone();
        match self.double_definition(t, &own) {
            Err(what) => return t.unsupported_at(self.span, what),
            Ok(errors) if !errors.is_empty() => {
                return errors.into_iter().for_each(|(span, message)| t.error_at(span, message));
            }
            Ok(_) => {}
        }
        if let Some(what) = self.name_clash(t) {
            let unimplemented = if self.is_concrete(t) { self.unimplemented(t, false) } else { None };
            t.unsupported_at(self.span, unimplemented.unwrap_or(what));
        }
        self.private_overrides(t, &own);
        if self.type_overrides(t, &own) {
            return;
        }
        if let Some(what) = self.member_refusal(t, own.clone()) {
            return t.unsupported_at(self.span, what);
        }
        let inherited_errors = self.inherited_overrides(t);
        if self.weaker_access(t, &own) {
            return;
        }
        if !t.diags.has_errors() && self.incompatible_type(t, &own) {
            return t.unsupported_at(self.span, "override with an incompatible type");
        }
        t.waiting_overrides.val_params.push(self.clone());
        self.bridge_clashes(t, &own);
        self.unroll_clashes(t, &own);
        if self.overrides_nothing(t) {
            return t.unsupported_at(self.span, "member overriding nothing");
        }
        if !inherited_errors && self.inherited_conflict(t) {
            t.unsupported_at(self.span, "conflicting inherited members");
        }
        let class = t.u.symbol(self.cls);
        if class.flags.has(ABSTRACT) || class.flags.has(TRAIT) {
            return;
        }
        if has_macro_annotation(t.u, self.cls) {
            return match t.macros {
                Some(_) => t.waiting_overrides.macro_annotated.push(self),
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
}

/// Whether the type of `sym` has an error in it (dotty's `isErroneous`).
pub fn is_erroneous(t: &mut Typer<'_>, sym: SymbolId) -> bool {
    let info = t.u.info(sym);
    t.type_parts(info).into_iter().any(|p| *t.u.ty(p) == tasty::Type::Error)
}

/// The term members of class `c` named `name` that a subclass can override, the `val` parameters
/// of a library class included, those of a JDK class of the library as its class file declares
/// them.
fn overridable(u: &mut Universe, c: SymbolId, name: &str) -> Vec<SymbolId> {
    let decls = u.jdk_viewed_decls(c);
    let keep = |&&d: &&SymbolId| {
        let s = u.symbol(d);
        s.name == name && (s.is_term_member() || is_library_class_param(u, d)) && !s.is_private()
    };
    decls.iter().filter(keep).copied().collect()
}

/// Determines whether `m` is the parameter of a library class, a field.
pub fn is_library_class_param(u: &Universe, m: SymbolId) -> bool {
    let s = u.symbol(m);
    s.tree.is_some() && s.kind == Kind::Param && s.owner.is_some_and(|o| u.is_class(o))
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
