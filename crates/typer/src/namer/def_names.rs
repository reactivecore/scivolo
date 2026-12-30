// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//! The checks of a definition's name: `$` in it (dotty's `checkDefName`) and a core class of
//! package `scala` redefined (dotty's `normalizeName`).

use crate::typer::Typer;
use names::{nme, tpnme};
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{Attrs, NodeId};
use syntax::diag::{ErrorMessageId, Message};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Warns if `name` of definition `tree` with flags `flags` owned by `owner` contains a `$`
    /// (before the trailing one of a module class) and the source spells it out at the
    /// definition (no name dotty derives).
    pub fn check_def_name(&mut self, tree: NodeId, name: &str, flags: FlagSet, owner: SymbolId) {
        let span = self.ast.span(tree);
        let synthetic_owner = || self.syms.flags.get(&owner).is_some_and(|o| o.is(f::SYNTHETIC));
        let module = flags.is(f::MODULE) && name.ends_with('$');
        let dollars = name.len() == 1 || name == "$$";
        let exempt = !self.dollar_names_warned
            || self.ast.attrs(tree).contains(Attrs::BACKQUOTED)
            || span.is_synthetic()
            || !span.exists()
            || flags.is_one_of(f::SYNTHETIC.or(f::ACCESSOR).or(f::CASE_ACCESSOR))
            || flags.is(f::PARAM) && synthetic_owner()
            || flags.is(f::JAVA_DEFINED)
            || dollars;
        let max = if module { name.len() - 1 } else { name.len() };
        let written = self.ast.dollar_ident_at(span.point()).is_some_and(|n| self.text(n) == &name[..max]);
        if exempt || !written {
            return;
        }
        let shown = name.strip_suffix('$').unwrap_or(name);
        let start = span.point();
        let msg = Message::syntax(
            ErrorMessageId::IllegalIdentifier,
            format!(
                "The identifier `{shown}` should not contain `$`, which is reserved for internal compiler use."
            ),
        );
        self.diags.warning_at(start, start + max as u32, start, msg);
    }

    /// Reports dotty's `IllegalRedefinitionOfStandardKind` for a class, object, `val` or `def`
    /// `tree` of kind `kind` named `name` with flags `flags` directly in package `scala` whose name
    /// is that of a core class the compiler defines, as `package scala; object Null`
    /// (dotty's `Desugar.normalizeName`). An object is checked at its class.
    pub fn check_reserved_name(
        &mut self,
        tree: NodeId,
        name: &str,
        kind: Kind,
        flags: FlagSet,
        owner: SymbolId,
    ) {
        let module_class = kind == Kind::Class && flags.is(f::MODULE);
        let name = if module_class { tasty::module_name(name).unwrap_or(name) } else { name };
        let applies = matches!(kind, Kind::Class | Kind::Val | Kind::Def)
            && !flags.is_one_of(f::JAVA_DEFINED.or(f::SYNTHETIC).or(f::PARAM))
            && !(kind == Kind::Val && flags.is(f::MODULE))
            && RESERVED_SCALA_CLASS_NAMES.contains(&name)
            && self.u.package(nme::SCALA) == Some(owner);
        let span = self.ast.span(tree);
        if !applies || span.is_synthetic() {
            return;
        }
        let kind = if kind == Kind::Class && !module_class { "class" } else { "object" };
        let msg = Message::syntax(
            ErrorMessageId::IllegalRedefinitionOfStandardKind,
            format!("illegal redefinition of standard {kind} {name}"),
        );
        let start = span.point();
        self.diags.error_at(start, start + name.len() as u32, start, msg);
    }
}

/// The names of the classes of package `scala` the compiler defines (dotty's
/// `reservedScalaClassNames`).
const RESERVED_SCALA_CLASS_NAMES: [&str; 13] = [
    tpnme::ANY,
    tpnme::MATCHABLE,
    tpnme::ANY_REF,
    tpnme::ANY_KIND,
    "&",
    "|",
    "<repeated>",
    "<byname>",
    tpnme::NULL,
    tpnme::NOTHING,
    tpnme::SINGLETON,
    "<context-bound-companion>",
    "maybeCapability",
];
