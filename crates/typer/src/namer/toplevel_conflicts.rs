// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Definitions of a package that conflict with one in another group of its top-level
//! definitions (dotty's `Namer.checkNoConflict` for packages and package objects).

use crate::typer::Typer;
use names::nme;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::{Kind, SymbolId};

/// dotty's `NoConstructorProxyNeededFlags`.
pub const NO_CONSTRUCTOR_PROXY: f::FlagSet =
    f::ABSTRACT.or(f::TRAIT).or(f::CASE).or(f::SYNTHETIC).or(f::INVISIBLE);

impl Typer<'_> {
    /// Determines the name a definition or export forwarder at `span` of `name` and `kind` in
    /// `owner` is entered with: `name`, or a fresh one after an `AlreadyDefined` error if it
    /// conflicts with a definition in another group of top-level definitions of the package
    /// (dotty's `checkNoConflict` and `freshened`).
    pub fn checked_toplevel_name(&mut self, span: Span, name: String, kind: Kind, owner: SymbolId) -> String {
        if !self.check_toplevel_conflict(span, &name, kind, owner) {
            return name;
        }
        let fresh = self.fresh_name(span, &name, names::name_kinds::UNIQUE);
        self.text(fresh).to_owned()
    }

    /// Reports dotty's `AlreadyDefined` at `span` for `name` of `kind` in `owner` if a
    /// definition of this run with that name, or a package, is in another group of top-level
    /// definitions of the package: in the package itself or in another package object for a
    /// member of a package object, in a package object for a member of a package. A concrete class
    /// without a companion counts as a term too, as dotty's constructor companion. `private` members of a
    /// named package object do not conflict. Returns whether it reported.
    fn check_toplevel_conflict(&mut self, span: Span, name: &str, kind: Kind, owner: SymbolId) -> bool {
        if name == nme::CONSTRUCTOR {
            return false;
        }
        let groups = match self.u.symbol(owner).owner {
            _ if self.u.symbol(owner).kind == Kind::Package => self.package_objects_of(owner, None),
            Some(package) if self.u.is_package_object(owner) => {
                let mut groups = vec![package];
                groups.extend(self.package_objects_of(package, Some(owner)));
                groups
            }
            _ => return false,
        };
        let is_type = !kind.is_term();
        let Some(other) = groups.into_iter().find_map(|g| self.conflicting_in(g, name, is_type)) else {
            return false;
        };
        let text = self.already_defined(name, is_type, other, None);
        self.error_at(span, already_defined_message(text));
        true
    }

    /// Reports dotty's `PkgDuplicateSymbol` at the first package of package clause `pid` in
    /// package `owner` that does not exist yet while its owner has a type of that name, as
    /// `package id` after `trait id` in the same package (dotty's `createPackageSymbol`).
    /// A package of the root package is not checked against the empty package's types, as
    /// `class id` beside `package id`. Runs before the clause's packages are entered.
    pub fn check_package_clause(&mut self, pid: NodeId, owner: SymbolId) {
        let mut parts = Vec::new();
        let mut at = pid;
        while let Tree::Select { qualifier, name } = *self.ast.tree(at) {
            parts.push((at, name.name));
            at = qualifier;
        }
        let Tree::Ident { name } = *self.ast.tree(at) else { return };
        let mut pkg = owner;
        if self.text(name.name) == nme::ROOT_PKG {
            pkg = self.u.root();
        } else {
            parts.push((at, name.name));
        }
        for (part, name) in parts.into_iter().rev() {
            let text = self.text(name).to_owned();
            let full = match pkg == self.u.root() {
                true => text.clone(),
                false => format!("{}.{text}", self.u.full_name(pkg)),
            };
            if let Some(next) = self.u.package(&full) {
                pkg = next;
                continue;
            }
            if pkg == self.u.root() {
                return;
            }
            let decls = self.u.decls_named(pkg, text.as_str());
            if let Some(existing) = decls.into_iter().find(|&d| self.u.is_type_symbol(d)) {
                let shown = self.syms.described(self.u, existing);
                let text = format!("Trying to define package with same name as {shown}");
                let id =
                    MessageId { code: ErrorMessageId::PkgDuplicateSymbol, kind: "Naming", explained: false };
                self.error_at(self.ast.span(part), Message { text, id: Some(id) });
            }
            return;
        }
    }

    /// The package objects of this run in `package` but `except`.
    fn package_objects_of(&self, package: SymbolId, except: Option<SymbolId>) -> Vec<SymbolId> {
        let decls = &self.u.symbol(package).decls;
        let objects =
            decls.iter().copied().filter(|&d| self.syms.is_script(d) && self.u.is_package_object(d));
        objects.filter(|&d| Some(d) != except).collect()
    }

    /// A definition of this run named `name` in `group`, a type if `is_type`, else a term, a
    /// package or a class without a companion in a package; the packages of the root package do not
    /// conflict with the definitions of the empty package.
    fn conflicting_in(&self, group: SymbolId, name: &str, is_type: bool) -> Option<SymbolId> {
        let in_package = self.u.symbol(group).kind == Kind::Package;
        let holds_packages = in_package && group != self.u.root();
        let package = |d: SymbolId| holds_packages && self.u.symbol(d).kind == Kind::Package;
        let named: Vec<SymbolId> = (self.u.symbol(group).decls.iter().copied())
            .filter(|&d| (self.syms.is_script(d) || package(d)) && self.u.symbol(d).name == name)
            .filter(|&d| in_package || !self.syms.flags_of(d).is(f::PRIVATE))
            .collect();
        let same = named.iter().copied().find(|&d| self.u.is_type_symbol(d) == is_type);
        let companionless = || {
            let class = named.iter().copied().find(|&d| self.has_constructor_companion(d));
            class.filter(|_| in_package && !is_type && same.is_none())
        };
        same.or_else(companionless)
    }

    /// Determines whether `class` gets dotty's constructor companion when it has no companion:
    /// a concrete class that is neither a trait, a case class nor synthetic
    /// (dotty's `needsConstructorProxies`).
    pub fn has_constructor_companion(&self, class: SymbolId) -> bool {
        let flags = self.syms.flags_of(class);
        self.u.is_class(class) && !self.u.is_module_class(class) && !flags.is_one_of(NO_CONSTRUCTOR_PROXY)
    }

    /// dotty's `AlreadyDefined` text for `name` and `conflicting`, with the path of the file
    /// `conflicting` is defined in, if known; without it for a conflict in a class or a local
    /// scope of `local_owner`.
    pub fn already_defined(
        &self,
        name: &str,
        is_type: bool,
        conflicting: SymbolId,
        local_owner: Option<SymbolId>,
    ) -> String {
        let s = self.u.symbol(conflicting);
        if s.kind == Kind::Package {
            let owner = s.owner.map_or(String::new(), |o| format!(" in package {}", self.u.full_name(o)));
            return format!("{name} is already defined as package {}{owner}", self.u.full_name(conflicting));
        }
        let described = match self.u.is_module(conflicting) {
            true => format!("object {}", s.name),
            false => self.syms.described(self.u, conflicting),
        };
        let tree = self.syms.def_trees.get(&conflicting).copied();
        let file = tree.and_then(|t| self.files.names.get(self.file_of(self.ast.span(t))));
        let place = match local_owner {
            Some(_) => String::new(),
            None => file.map_or(String::new(), |f| format!(" in {f}")),
        };
        let method_owner = local_owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Def);
        if is_type == self.u.is_type_symbol(conflicting) {
            let flags = self.syms.flags_of(conflicting);
            let note = match () {
                _ if flags.is(f::GIVEN) && name.starts_with("given_") => GIVEN_NOTE,
                _ if s.kind == Kind::Def || method_owner => OVERLOAD_NOTE,
                _ => "",
            };
            format!("{name} is already defined as {described}{place}{note}")
        } else {
            format!("{name} clashes with {described}{place}; the two must be defined together")
        }
    }
}

/// Dotty's `AlreadyDefined` with its text, `text`.
pub fn already_defined_message(text: String) -> Message {
    Message {
        text,
        id: Some(MessageId { code: ErrorMessageId::AlreadyDefined, kind: "Naming", explained: false }),
    }
}

/// dotty's note on a conflict with a method.
const OVERLOAD_NOTE: &str =
    "\n\nNote that overloaded methods must all be defined in the same group of toplevel definitions";

/// dotty's note on a conflict with an anonymous given, without its example.
const GIVEN_NOTE: &str = "\n\nProvide an explicit, unique name to given definitions,\nsince the names assigned to anonymous givens may clash.";
