// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The definitions `@main`, `@unroll` and `@publicInBinary` may stand on (dotty's
//! `Checking.checkAnnotApplicable`, `PostTyper.isValidUnrolledMethod`, `Checking.checkWellFormed`).

use crate::typer::Typer;
use crate::typer::errors::illegal_unroll_placement;
use names::nme;
use syntax::ast::NodeId;
use syntax::ast::flags as f;
use tasty::tags::{CASE, FINAL};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Reports `@main` annotation `annot` of method `sym` where dotty's `checkAnnotApplicable`
    /// does: in a class or a local scope, or in an object in one.
    pub fn check_main_owner(&mut self, sym: SymbolId, annot: NodeId) {
        let s = self.u.symbol(sym);
        let (kind, owner) = (s.kind, s.owner);
        if kind == Kind::Def && !owner.is_some_and(|o| self.u.is_static_owner(o)) {
            let name = &self.u.symbol(sym).name;
            let text =
                format!("method {name} cannot be a main method since it cannot be accessed statically");
            self.error_at(self.ast.span(annot), text);
        }
    }

    /// Checks `@unroll` annotation `annot` of `sym`, defined by `tree`: refused unless `sym` is a
    /// parameter with a default argument of a constructor or of a final member method; E207 for
    /// one of a trait constructor, of `copy` of a case class or of `apply` or `fromProduct` of its
    /// companion (dotty's `PostTyper.isValidUnrolledMethod`).
    pub fn check_unroll(&mut self, sym: SymbolId, tree: NodeId, annot: NodeId) {
        let flags = self.syms.flags.get(&sym).copied().unwrap_or_default();
        if flags.is(f::PARAM_ACCESSOR) {
            return;
        }
        let has_default = flags.is(f::HAS_DEFAULT);
        let method = self.u.symbol(sym).owner.filter(|_| self.u.symbol(sym).kind == Kind::Param);
        let class =
            method.and_then(|m| self.u.symbol(m).owner).filter(|&c| self.u.symbol(c).kind == Kind::Class);
        let unrollable = method.zip(class).is_some_and(|(m, c)| {
            let final_method = self.syms.flags.get(&m).is_some_and(|fl| fl.is(f::FINAL));
            let final_class = self.u.symbol(c).flags.has(FINAL) || self.u.is_module_class(c);
            self.u.symbol(m).name == nme::CONSTRUCTOR || final_method || final_class
        });
        let (Some(method), Some(class), true) = (method, class, has_default && unrollable) else {
            self.unsupported(annot, "@unroll other than on a defaulted parameter of a final method");
            return;
        };

        if let Some(text) = self.duplicated_unroll(method, class) {
            let span = self.ast.span(tree).focus();
            self.error_at(span, illegal_unroll_placement(text));
        }
    }

    /// Reports `@publicInBinary` on `sym`, defined by `tree`, where dotty's `checkWellFormed` does:
    /// on an enum or enum case, a class, trait or type other than a given's, a local definition
    /// other than a constructor parameter, a constructor parameter without `val`, or a private
    /// definition without a qualifier.
    pub fn check_public_in_binary(&mut self, sym: SymbolId, tree: NodeId) {
        let flags = self.syms.flags.get(&sym).copied().unwrap_or_default();
        let s = self.u.symbol(sym);
        let (kind, owner, name) = (s.kind, s.owner, s.name.clone());
        let owner_kind = owner.map(|o| self.u.symbol(o).kind);
        let constructor_param =
            kind == Kind::Param && owner.is_some_and(|o| self.u.symbol(o).name == nme::CONSTRUCTOR);
        let given = flags.is(f::GIVEN) || self.u.companion_module(sym).is_some_and(|m| self.is_given(m));
        let text = if flags.is(f::ENUM) {
            "@publicInBinary cannot be used on enum definitions".to_owned()
        } else if kind.is_type() && !self.u.is_module_class(sym) && !given {
            let shown = match kind {
                Kind::Class if self.u.is_trait(sym) => "trait",
                Kind::Class => "class",
                _ => "type",
            };
            format!("@publicInBinary cannot be used on {shown} definitions")
        } else if !matches!(owner_kind, Some(Kind::Class | Kind::Package)) && !constructor_param {
            "@publicInBinary cannot be used on local definitions".to_owned()
        } else if flags.is(f::PARAM_ACCESSOR) && flags.is(f::PRIVATE) {
            "@publicInBinary cannot be non `val` constructor parameters".to_owned()
        } else if flags.is(f::PRIVATE)
            && !self.syms.private_within.contains_key(&sym)
            && name != nme::CONSTRUCTOR
        {
            let owner =
                owner.map(|o| self.u.symbol(o).name.trim_end_matches('$').to_owned()).unwrap_or_default();
            format!(
                "@publicInBinary cannot be used on private definitions\n\nConsider using `private[{owner}]` or \
                 `protected` instead"
            )
        } else {
            return;
        };
        let span = self.ast.span(tree).focus();
        self.error_at(span, text);
    }

    /// Whether `s` is a given, by its flags in the unit or else in the universe.
    fn is_given(&self, s: SymbolId) -> bool {
        match self.syms.flags.get(&s) {
            Some(flags) => flags.is(f::GIVEN),
            None => self.u.symbol(s).flags.has(tasty::tags::GIVEN),
        }
    }

    /// dotty's `IllegalUnrollPlacement` text for parameters of final `method` of `class` if
    /// unrolling them is not supported: of a trait constructor, of `copy` of a case class or of
    /// `apply` or `fromProduct` of its companion.
    fn duplicated_unroll(&mut self, method: SymbolId, class: SymbolId) -> Option<String> {
        let name = self.u.symbol(method).name.clone();
        let is_case = |t: &mut Self, c: SymbolId| t.u.symbol(c).flags.has(CASE);
        let prefix = format!("Cannot unroll parameters of method {name}");
        if name == nme::CONSTRUCTOR {
            return self.u.is_trait(class).then(|| {
                "implementation restriction: Cannot unroll parameters of a trait constructor".to_owned()
            });
        }
        let companion = self.u.is_module_class(class).then(|| self.u.companion_class(class)).flatten();
        if companion.is_some_and(|c| is_case(self, c)) && [nme::APPLY, nme::FROM_PRODUCT].contains(&&*name) {
            return Some(format!(
                "{prefix} of a case class companion object: please annotate the class constructor instead"
            ));
        }
        (is_case(self, class) && name == nme::COPY)
            .then(|| format!("{prefix} of a case class: please annotate the class constructor instead"))
    }
}
