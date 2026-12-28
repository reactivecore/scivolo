// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Inheritance that dotty rejects, with its error, or the subset leaves out.

use crate::typer::Typer;
use crate::typer::errors::message;
use syntax::ast::NodeId;
use syntax::ast::flags as f;
use syntax::diag::ErrorMessageId::{self, *};
use tasty::tags::{CASE, ENUM, LAZY, OBJECT, SEALED, TRAIT};
use tasty::{Kind, SymbolId, TypeId};

impl Typer<'_> {
    /// Checks parent type `parent` of class `cls`, defined by `tree`, with the class types
    /// `before` before it; its tree is `p`. Reports what dotty's `checkedParentType`,
    /// `typedParent` and `checkCaseInheritance` report:
    ///
    /// - at `p`: a class extending itself (E110), a class other than the first parent (E104), a
    ///   class extended twice, a case class with a case class among its superclasses;
    /// - at the name of `cls`: a final class (E093), a sealed class of another file (E112);
    /// - at `tree`: an enum class of a class other than its cases (E125).
    ///
    /// Refuses a parent with an unstable prefix and one `scala2_parent_refusal` refuses. Returns
    /// whether the parent may be one of the class.
    pub fn check_parent(
        &mut self,
        (cls, tree): (SymbolId, NodeId),
        p: NodeId,
        parent: TypeId,
        before: &[TypeId],
    ) -> bool {
        let Some(c) = self.u.class_symbol(parent) else { return true };
        let at = self.ast.span(p);
        let cyclic = c == cls || self.u.derives_from(c, cls);
        let (shown_cls, shown) = (self.syms.described(self.u, cls), self.syms.described(self.u, c));
        if cyclic {
            let text = format!("Cyclic inheritance: {shown_cls} extends itself");
            self.error_at(at, message(CyclicInheritance, "Syntax", true, text));
            return false;
        }

        let twice = before.iter().any(|&t| self.u.class_symbol(t) == Some(c));
        if !before.is_empty() && !self.u.is_trait(c) {
            let text = format!("{shown} is not a trait");
            self.error_at(at, message(TraitIsExpected, "Syntax", true, text));
        } else if at.is_source_derived() && twice {
            self.error_at(at, format!("{shown} is extended twice"));
        }
        self.check_case_inheritance(cls, p, c);

        if self.has_unstable_prefix(parent) {
            self.unsupported(p, "parent with an unstable prefix");
        } else if let Some((code, text)) = self.closed_class_error(cls, c) {
            self.error_at(self.ast.span(tree).focus(), message(code, "Syntax", true, text));
            return code != ExtendFinalClass;
        } else if before.is_empty() && self.extends_enum_by_hand(cls, c) {
            let owner = self.u.symbol(cls).owner.map(|o| self.syms.described(self.u, o));
            let (owner, name) = (owner.unwrap_or_default(), &self.u.symbol(c).name);
            let text =
                format!("{shown_cls} in {owner} extends enum {name}, but extending enums is prohibited.");
            self.error_at(self.ast.span(tree), message(ClassCannotExtendEnum, "Syntax", false, text));
        } else if let Some(why) = self.scala2_parent_refusal(c) {
            self.unsupported_text(p, why);
        }
        true
    }

    /// Whether class type `t` is selected from a class, as `C#D`.
    fn has_unstable_prefix(&mut self, t: TypeId) -> bool {
        let tycon = self.u.applied(t).map_or(t, |(t, _)| t);
        let prefix = match self.u.sym_ref(tycon) {
            Some((pre, _)) => pre,
            None => self.u.type_ref(tycon).map(|(pre, _)| pre),
        };
        prefix.is_some_and(|pre| self.u.sym_of(pre).is_some_and(|s| self.u.symbol(s).kind == Kind::Class))
    }

    /// Determines dotty's error for class `cls` extending `c`, a class final as dotty sees it
    /// (`is_class_final_as_in_jdk`) or an object, or a sealed class of another file.
    fn closed_class_error(&mut self, cls: SymbolId, c: SymbolId) -> Option<(ErrorMessageId, String)> {
        let flags = self.u.symbol(c).flags;
        let enum_value = flags.has(ENUM) && self.is_derived_value_class(c);
        let shown = self.syms.described(self.u, c);
        if self.u.is_class_final_as_in_jdk(c) && !enum_value || flags.has(OBJECT) {
            let cls = self.syms.described(self.u, cls);
            return Some((ExtendFinalClass, format!("{cls} cannot extend final {shown}")));
        }
        let file =
            |t: &Self, s: SymbolId| t.syms.def_trees.get(&s).map(|&d| t.ast.span(d)).map(|at| t.file_of(at));
        let other_file = file(self, c) != file(self, cls);
        (flags.has(SEALED) && !self.u.is_java_defined(c) && other_file).then(|| {
            (UnableToExtendSealedClass, format!("Cannot extend sealed {shown} in a different source file"))
        })
    }

    /// Whether `c` is an enum class, and `cls` neither an enum case nor the class of an enum value
    /// (dotty's `checkEnum`).
    fn extends_enum_by_hand(&self, cls: SymbolId, c: SymbolId) -> bool {
        let is_enum = |flags: tasty::Flags| flags.has(ENUM) && !flags.has(OBJECT);
        is_enum(self.u.symbol(c).flags)
            && !self.u.is_java_defined(c)
            && !self.syms.flags_of(cls).is_all_of(f::ENUM.or(f::CASE))
            && !self.is_enum_anonym_class(cls)
    }

    /// Reports at parent tree `p` a case class `cls` whose superclass `c` is a case class or has
    /// one among its superclasses.
    fn check_case_inheritance(&mut self, cls: SymbolId, p: NodeId, c: SymbolId) {
        if !self.syms.flags.get(&cls).is_some_and(|fl| fl.is(f::CASE)) {
            return;
        }
        let case_class = |t: &Self, b: SymbolId| {
            let flags = t.u.symbol(b).flags;
            flags.has(CASE) && !flags.has(TRAIT)
        };
        if let Some(base) = self.u.linearization(c).into_iter().find(|&b| case_class(self, b)) {
            let (cls, base) = (self.syms.described(self.u, cls), self.syms.described(self.u, base));
            let text = format!(
                "case {cls} has case ancestor {base}, but case-to-case inheritance is prohibited.\nTo overcome \
                 this limitation, use extractors to pattern match on non-leaf nodes."
            );
            self.error_at(self.ast.span(p), text);
        }
    }

    /// Reports object class `cls`, defined by `tree`, in a trait that is not an `Object`, as
    /// `object O` in `trait T extends Any`, values between them skipped (dotty's `skipWeakOwner`).
    pub fn check_module_owner(&mut self, cls: SymbolId, tree: NodeId) {
        if !self.u.symbol(cls).flags.has(OBJECT) {
            return;
        }
        let mut owner = self.u.symbol(cls).owner;
        while let Some(o) = owner {
            let sym = self.u.symbol(o);
            if sym.kind != Kind::Val || sym.flags.has(LAZY) {
                break;
            }
            owner = sym.owner;
        }
        let Some(o) = owner else { return };
        let object = self.u.defn().object;
        if self.u.symbol(o).flags.has(TRAIT) && !self.u.derives_from(o, object) {
            let (cls, owner) = (self.syms.described(self.u, cls), self.syms.described(self.u, o));
            self.error_at(self.ast.span(tree), format!("{cls} cannot be defined in universal {owner}"));
        }
    }
}
