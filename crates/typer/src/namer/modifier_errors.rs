// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The modifiers a definition may not have (dotty's `Checking.checkWellFormed`,
//! `Namer.checkFlags`).

use crate::typer::Typer;
use crate::typer::errors::message;
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{NodeId, Span};
use syntax::diag::ErrorMessageId::{self, *};
use syntax::diag::Message;
use tasty::tags::{EXTENSION, INFIX, OBJECT, TRAIT};
use tasty::{Kind, SymbolId};

/// The modifiers only classes have (dotty's `ClassOnlyFlags`).
const CLASS_ONLY: FlagSet = f::SEALED.or(f::OPEN).or(f::ABSTRACT.to_type_flags());

/// The pairs of modifiers no definition has both of.
const COMBINATIONS: [(FlagSet, FlagSet); 8] = [
    (f::FINAL, f::OPEN),
    (f::SEALED, f::OPEN),
    (f::FINAL, f::SEALED),
    (f::PRIVATE, f::PROTECTED),
    (f::ABSTRACT, f::OVERRIDE),
    (f::PRIVATE, f::OVERRIDE),
    (f::LAZY, f::INLINE),
    (f::ERASED, f::INLINE),
];

/// A definition whose modifiers are checked: its name, kind, owner and dotty flags.
pub struct Modified<'a> {
    pub name: &'a str,
    pub kind: Kind,
    pub owner: SymbolId,
    pub flags: FlagSet,
}

impl Modified<'_> {
    /// Shows the definition as dotty does, as `method f`.
    fn shown(&self) -> String {
        let kind = match self.kind {
            _ if self.kind.is_term() && self.flags.is(f::GIVEN) => "given instance",
            Kind::Class if self.flags.is(f::MODULE) => "object",
            Kind::Class if self.flags.is(f::TRAIT) => "trait",
            Kind::Class => "class",
            Kind::Def => "method",
            Kind::Type | Kind::TypeParam => "type",
            _ if self.flags.is(f::MODULE) => "object",
            _ if self.flags.is(f::MUTABLE) => "variable",
            _ if self.flags.is(f::LAZY) => "lazy value",
            _ => "value",
        };
        format!("{kind} {}", self.name.trim_end_matches('$'))
    }
}

/// Creates dotty's `ParamsNoInline` (E118), as for `def f(inline x: Int) = x`.
pub fn params_no_inline() -> Message {
    let text = "inline modifier can only be used for parameters of inline methods";
    message(ParamsNoInline, "Syntax", false, text.to_owned())
}

impl Typer<'_> {
    /// Reports at the name of definition `tree` the modifiers of `d` that dotty rejects:
    ///
    /// - one of the other kind of definition, as `lazy` on a type;
    /// - `transparent` on a method that is not inline, a type, an object or a final class;
    /// - `abstract`, `sealed` or `open` on a definition other than a class (E063);
    /// - `abstract override` outside a trait (E064), a final trait (E065);
    /// - no body outside a class (E067), or with `private` or `final` (E060), once annotations
    ///   are resolved, but `@native`;
    /// - `inline` on a class, type, object or variable and `lazy` on a method (E156);
    /// - `erased` on a definition other than a strict value (E218);
    /// - `inline` on a parameter of a class (E118), `implicit` on a type or trait (E062);
    /// - two that exclude each other, as `final open` or `private override`.
    pub fn check_modifiers(&mut self, tree: NodeId, d: Modified) {
        let at = self.ast.span(tree).focus();
        let is_type = !d.kind.is_term();
        let applicable = if is_type { d.flags.is_type_flags() } else { d.flags.is_term_flags() };
        if !applicable && !d.flags.is_empty() {
            let kind = if is_type { "type" } else { "value" };
            let shown = d.flags.flags_string();
            return self.error_at(at, format!("modifier(s) `{shown}` incompatible with {kind} definition"));
        }
        let flags = if is_type { d.flags.to_type_flags() } else { d.flags.to_term_flags() };
        let d = &Modified { flags, ..d };

        if d.kind == Kind::Val && !d.flags.is(f::TERM_PARAM) && d.name.ends_with("_=") {
            self.error_at(at, "Names of vals or vars may not end in `_=`");
        }
        if d.flags.is_all_of(f::INLINE.or(f::PARAM_ACCESSOR)) {
            self.error_at(at, params_no_inline());
        }
        if is_type && d.flags.is(f::IMPLICIT) && (d.kind != Kind::Class || d.flags.is(f::TRAIT)) {
            let text = "implicit modifier cannot be used for types or traits";
            self.modifier_error(at, TypesAndTraitsCantBeImplicit, text);
        }
        self.check_transparent(at, d);
        self.check_class_modifiers(at, d);
        if !self.await_annotations(tree, d) {
            self.check_declared_modifiers(at, d);
        }
        self.check_applicable(tree, d);
        self.check_combinations(at, d);
    }

    /// Reports `transparent` on `d` unless it is an inline method, a class that may be extended or,
    /// with capture checking, a variable of a class.
    fn check_transparent(&mut self, at: Span, d: &Modified) {
        if !d.flags.is(f::TRANSPARENT) {
            return;
        }
        if !d.kind.is_term() {
            if d.kind != Kind::Class || d.flags.is_one_of(f::FINAL.or(f::MODULE)) {
                self.error_at(at, "`transparent` can only be used for extensible classes and traits");
            }
            return;
        }
        let cc = self.features.capture_checking();
        let field =
            d.flags.is(f::MUTABLE) && !d.flags.is(f::METHOD) && self.u.symbol(d.owner).kind == Kind::Class;
        if !(d.kind == Kind::Def && d.flags.is(f::INLINE) || cc && field) {
            let fields = if cc { " and mutable fields" } else { "" };
            self.error_at(at, format!("`transparent` can only be used for inline methods{fields}"));
        }
    }

    /// Reports the modifiers of classes on another definition, `abstract override` outside a
    /// trait and a final trait.
    fn check_class_modifiers(&mut self, at: Span, d: &Modified) {
        if d.kind != Kind::Class && d.flags.is(f::ABSTRACT) {
            let text = "abstract modifier can be used only for classes; it should be omitted for abstract \
                        members";
            self.modifier_error(at, OnlyClassesCanBeAbstract, text);
        }
        if d.kind != Kind::Class && !d.kind.is_term() && d.flags.is_one_of(CLASS_ONLY) {
            let illegal = d.flags.and(CLASS_ONLY).flags_string();
            self.error_at(at, format!("only classes can be {illegal}"));
        }
        if d.flags.is(f::ABS_OVERRIDE) && !self.u.symbol(d.owner).flags.has(TRAIT) {
            let text = "abstract override modifier only allowed for members of traits";
            self.modifier_error(at, AbstractOverrideOnlyInTraits, text);
        }
        if d.flags.is(f::TRAIT) && d.flags.is(f::FINAL) {
            let text = format!("{} may not be final", d.shown());
            self.error_at(at, message(TraitsMayNotBeFinal, "Syntax", true, text));
        }
        if d.flags.is_one_of(f::TRAIT.or(f::ABSTRACT.to_type_flags())) && d.flags.is(f::OPEN) {
            let text = "Modifier open is redundant for this definition".to_owned();
            self.warning_at(at, message(RedundantModifier, "Syntax", false, text));
        }
    }

    /// Reports a declaration `d` of a term without a body outside a class, as in an object, or
    /// with `private` or `final`.
    pub fn check_declared_modifiers(&mut self, at: Span, d: &Modified) {
        if !d.kind.is_term() || !d.flags.is(f::DEFERRED) || d.flags.is(f::TERM_PARAM) {
            return;
        }
        let owner = self.u.symbol(d.owner);
        let anonymous = owner.name == names::nme::ANON_CLASS;
        if owner.kind != Kind::Class || owner.flags.has(OBJECT) || anonymous {
            let shown = d.shown();
            let text = format!(
                "Declaration of {shown} not allowed here: only classes can have declared but undefined members"
            );
            let id = OnlyClassesCanHaveDeclaredButUndefinedMembers;
            self.error_at(at, message(id, "Syntax", d.flags.is(f::MUTABLE), text));
        }
        for flag in [f::PRIVATE, f::FINAL] {
            if d.flags.is(flag) {
                let text = format!("abstract {} may not have `{}` modifier", d.shown(), flag.flags_string());
                self.modifier_error(at, AbstractMemberMayNotHaveModifier, &text);
            }
        }
    }

    /// Reports `inline` on a type, object or variable, `lazy` on a method or variable and
    /// `erased` on a definition other than a strict value.
    fn check_applicable(&mut self, tree: NodeId, d: &Modified) {
        let variable = d.flags.is(f::MUTABLE) && (!d.flags.is(f::METHOD) || d.flags.is(f::ACCESSOR));
        let inline_ok = d.kind.is_term() && !d.flags.is(f::MODULE) && !variable;
        let misplaced = [(f::INLINE, inline_ok), (f::LAZY, !d.flags.is_one_of(f::METHOD.or(f::MUTABLE)))];
        for (flag, ok) in misplaced {
            if d.flags.is(flag) && !d.flags.is(f::SYNTHETIC) && !ok {
                self.report_misplaced_modifier(tree, flag);
            }
        }
        let strict_value = d.kind == Kind::Val && !d.flags.is_one_of(f::MUTABLE.or(f::LAZY));
        if d.flags.is(f::ERASED) && !d.flags.is(f::MACRO) && !strict_value {
            let text = "`erased` is not allowed for this kind of definition.".to_owned();
            let at = self.ast.span(tree).focus();
            self.error_at(at, message(IllegalErasedDef, "Type", true, text));
        }
    }

    /// Reports two modifiers of `d` that exclude each other.
    fn check_combinations(&mut self, at: Span, d: &Modified) {
        let opaque = [(f::PRIVATE, f::OPAQUE)];
        let only_types = if d.kind == Kind::Type { &opaque[..] } else { &[] };
        for &(a, b) in COMBINATIONS.iter().chain(only_types) {
            if d.flags.is_all_of(a.or(b)) {
                let (a, b) = (a.flags_string(), b.flags_string());
                let shown = d.shown();
                self.error_at(at, format!("illegal combination of modifiers: `{a}` and `{b}` for: {shown}"));
            }
        }
        if d.flags.is_all_of(f::TRACKED.or(f::MUTABLE)) {
            self.error_at(at, "mutable variables may not be `tracked`");
        }
        if d.flags.is_all_of(f::LAZY.or(f::PARAM_ACCESSOR)) {
            self.error_at(at, "parameter may not be `lazy`");
        }
    }

    /// Reports a top-level `infix def` or `infix val` that is no extension method, `sym` of
    /// definition `tree`.
    pub fn check_toplevel_infix(&mut self, sym: SymbolId, tree: NodeId) {
        let s = self.u.symbol(sym);
        if s.flags.has(INFIX)
            && !s.flags.has(EXTENSION)
            && !self.u.is_type_symbol(sym)
            && s.owner.is_some_and(|o| crate::defn::is_named_package_object(self.u, o))
        {
            self.report_misplaced_modifier(tree, f::INFIX);
        }
    }

    /// Reports at the name of definition `tree` that it may not have modifier `flag` (dotty's
    /// `ModifierNotAllowedForDefinition`, E156).
    fn report_misplaced_modifier(&mut self, tree: NodeId, flag: FlagSet) {
        let text = format!("Modifier {} is not allowed for this definition", flag.flags_string());
        let at = self.ast.span(tree).focus();
        self.error_at(at, message(ModifierNotAllowedForDefinition, "Syntax", flag == f::INFIX, text));
    }

    fn modifier_error(&mut self, at: Span, code: ErrorMessageId, text: &str) {
        self.error_at(at, message(code, "Syntax", false, text.to_owned()));
    }
}
