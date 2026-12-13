// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! Definitions entered twice in one owner (dotty's `Namer.checkNoConflict`, and in a class
//! `Checking.checkNoDoubleDeclaration` as far as values go).

use crate::ctx::{Ctx, Level};
use crate::typer::Typer;
use names::{name_kinds, nme};
use syntax::ast::NodeId;
use syntax::ast::flags as f;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// The definition this unit entered already that definition `tree` of `name` and `kind` in
    /// `ctx` conflicts with, if any: in the owner if it is a class or package, else in the scope
    /// of `ctx`. Two methods of a class or package are left to `check_overrides`; in a class, a
    /// value and a method conflict only when all clauses of the method are empty.
    pub fn doubly_defined(&mut self, tree: NodeId, name: &str, kind: Kind, ctx: Ctx) -> Option<SymbolId> {
        if name == nme::ANON_CLASS {
            return None;
        }
        let owner = ctx.owner;
        let is_type = !kind.is_term();
        let in_class = self.u.symbol(owner).kind == Kind::Class;
        let getter = name.contains(name_kinds::DEFAULT_GETTER);
        let scope =
            self.levels.def_scope(ctx.level).filter(|&l| matches!(self.levels.get(l), Level::Scope(_)));
        let decls = match scope {
            Some(l) if !in_class && self.u.symbol(owner).kind != Kind::Package => {
                self.levels.scope_symbols(l)
            }
            _ => self.u.symbol(owner).decls.clone(),
        };
        let synthetic_tree = match *self.ast.tree(tree) {
            syntax::ast::Tree::DefDef { mods, .. } => self.ast.modifiers(mods).flags.is(f::SYNTHETIC),
            _ => false,
        };
        let retractable = in_class && self.is_retractable_name(owner, name);
        let is_local = !in_class && scope.is_some();
        for d in decls {
            let s = self.u.symbol(d);
            if !self.syms.flags.contains_key(&d) || s.name != name || self.u.is_type_symbol(d) != is_type {
                continue;
            }
            let synthetic = self.syms.flags.get(&d).is_some_and(|fl| fl.is(f::SYNTHETIC));
            if retractable && (synthetic || synthetic_tree) {
                continue;
            }
            let conflicts = match (kind, s.kind) {
                _ if is_type || getter => true,
                (Kind::Def, Kind::Val) => !in_class || self.is_nullary_def(tree),
                (Kind::Def, Kind::Def) => is_local,
                (Kind::Def, _) => false,
                (_, Kind::Def) => !in_class || self.is_nullary(d),
                _ => true,
            };
            if conflicts {
                return Some(d);
            }
        }
        None
    }

    /// Reports dotty's `AlreadyDefined` for definition `tree` of `name` and `kind` in `ctx` that
    /// conflicts with a definition of a local scope, or a type with one of a class, as `{ val a
    /// = 1; object a }`, and returns the fresh name to enter it with (dotty's `checkNoConflict`
    /// and `freshened`); `None` where it conflicts with nothing so or with a synthetic definition.
    pub fn checked_local_name(&mut self, tree: NodeId, name: &str, kind: Kind, ctx: Ctx) -> Option<String> {
        let owner = ctx.owner;
        let is_type = !kind.is_term();
        let owner_kind = self.u.symbol(owner).kind;
        if owner_kind == Kind::Package
            || self.u.is_package_object(owner)
            || owner_kind == Kind::Class && !is_type
        {
            return None;
        }
        let other = self.doubly_defined(tree, name, kind, ctx)?;
        let flags = self.syms.flags_of(other);
        if self.u.symbol(other).owner != Some(owner) || flags.is(f::SYNTHETIC) {
            return None;
        }

        let text = self.already_defined(name, is_type, other, Some(owner));
        self.error_at(self.ast.span(tree), super::toplevel_conflicts::already_defined_message(text));
        let fresh = self.fresh_name(self.ast.span(tree), name, name_kinds::UNIQUE);
        Some(self.text(fresh).to_owned())
    }

    /// Reports definition `tree` of `name` and `kind` in `owner`, a package or class, that
    /// conflicts with `other`, entered already, and returns the name to enter it with: in a
    /// package dotty's `AlreadyDefined` (E161, `checkNoConflict`) and a fresh name, as for two
    /// `object O` in one file; a term member of a class is entered with `name`, its
    /// `DoubleDefinition` left to `check_overrides` (`checkNoDoubleDeclaration`). `None` for
    /// the package objects of top-level definitions and elsewhere.
    pub fn report_double_definition(
        &mut self,
        tree: NodeId,
        (name, kind): (&str, Kind),
        other: SymbolId,
        owner: SymbolId,
    ) -> Option<String> {
        let span = self.ast.span(tree);
        match self.u.symbol(owner).kind {
            Kind::Package if !name.trim_end_matches('$').ends_with(nme::TOPLEVEL_SUFFIX) => {
                if !(kind == Kind::Class && name.ends_with('$')) {
                    let text = self.already_defined(name, !kind.is_term(), other, None);
                    self.error_at(span, super::toplevel_conflicts::already_defined_message(text));
                }
                let fresh = self.fresh_name(span, name, name_kinds::UNIQUE);
                Some(self.text(fresh).to_owned())
            }
            Kind::Class if kind.is_term() => Some(name.to_owned()),
            Kind::Class if kind == Kind::Class && name.ends_with('$') => {
                let fresh = self.fresh_name(span, name, name_kinds::UNIQUE);
                Some(self.text(fresh).to_owned())
            }
            _ => None,
        }
    }
}
