// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The symbols of `quotes.reflect`: owners, names and kinds.

use super::{Fallible, Refusal};
use crate::host::Host;
use names::{nme, tpnme};
use tasty::{Flags, Kind, Symbol, SymbolId, TypeId, Universe};

/// The flag bit of `Method`.
pub const METHOD: u8 = 2;

/// The symbols an expansion makes: the owner of its splice, the empty package and the root
/// package's value; the packages and stubs `Symbol.required*` makes; the deferred local values
/// `Symbol.newVal` makes; the owners of holes; the arguments of the macro; the annotations of
/// the classes it makes.
#[derive(Default)]
pub struct Made {
    pub macro_owner: Option<SymbolId>,
    pub empty_package: Option<SymbolId>,
    root_package: Option<SymbolId>,
    /// The packages `Symbol.required*` made for names a package lacks, by owner and name.
    pub phantoms: std::collections::HashMap<(SymbolId, String), SymbolId>,
    /// The stub symbols `Symbol.required*` made for names a term lacks.
    pub stubs: std::collections::HashSet<SymbolId>,
    /// The local values `Symbol.newVal` made with `Flags.Deferred`.
    pub deferred: std::collections::HashSet<SymbolId>,
    /// The stubs of the package loader's symbols without a definition, by package, name and
    /// whether a term.
    pub loader_stubs: std::collections::HashMap<(SymbolId, String, bool), SymbolId>,
    /// The TASTy file of each quote unpickled, by the quote's root and the root of its copy with
    /// its holes filled, and by the copy of a quote filling a hole.
    pub quote_files: std::collections::HashMap<typer::tpd::TNodeId, tasty::FileId>,
    /// The TASTy files of the class path that define symbols whose position was asked for.
    pub symbol_files: std::collections::HashSet<tasty::FileId>,
    /// The TASTy file of the quotes that hold each tree in them, outside the fillings of their
    /// holes; none for a tree in quotes of several files.
    pub held_files: rustc_hash::FxHashMap<typer::tpd::TNodeId, Option<tasty::FileId>>,
    /// The TASTy file of the trees of the macro's arguments that a library's inline method gave.
    pub inlined_files: rustc_hash::FxHashMap<typer::tpd::TNodeId, tasty::FileId>,
    /// The trees of the macro's arguments written in the code of `typeChecks`.
    pub checked_trees: rustc_hash::FxHashSet<typer::tpd::TNodeId>,
    /// The expressions of the quotes unpickled without holes and definitions, by their pickle.
    pub quote_cache: std::collections::HashMap<String, u32>,
    /// The copies of the trees filling quotes' holes.
    pub fillings: std::collections::HashSet<typer::tpd::TNodeId>,
    /// The file and span of the hole each copy of a filling placed at its hole has, none if its
    /// position is refused.
    pub at_holes: std::collections::HashMap<typer::tpd::TNodeId, Option<(tasty::FileId, syntax::ast::Span)>>,
    /// The trees and symbols `Tree.changeOwner` copied.
    pub copied: typer::inlining::Copies,
    pub args: super::from_symbol::Args,
    pub quote_definitions: super::definition_trees::QuoteDefinitions,
    pub annotations: typer::inlining::Annotations,
    /// The annotation trees of the definitions in the quotes unpickled, their holes filled once
    /// the macro looked at their quote.
    pub quote_annotations: typer::inlining::Annotations,
}

impl Host {
    /// The empty package, the owner of the definitions at the root (dotty's `EmptyPackageClass`).
    pub fn empty_package(&mut self) -> SymbolId {
        let root = self.u.root();
        let made = &mut self.made.empty_package;
        *made.get_or_insert_with(|| {
            local(&mut self.u, nme::EMPTY_PACKAGE, Kind::Package, root, Flags::default())
        })
    }

    /// The value `_root_` whose module class is the root (dotty's `RootPackage`).
    pub fn root_package(&mut self) -> SymbolId {
        let root = self.u.root();
        let made = &mut self.made.root_package;
        *made.get_or_insert_with(|| local(&mut self.u, nme::ROOT_PKG, Kind::Package, root, Flags::default()))
    }

    /// Determines whether `s` is the value `_root_` (dotty's `RootPackage`).
    pub fn is_root_package(&self, s: SymbolId) -> bool {
        self.made.root_package == Some(s)
    }

    /// `Symbol.companionModule`: of a package the package itself.
    pub fn companion_module(&mut self, s: Option<SymbolId>) -> Option<SymbolId> {
        let s = s?;
        if self.u.symbol(s).kind == Kind::Package {
            return Some(s);
        }
        self.reflect().companion_module(s)
    }

    /// `Symbol.declaredMethod`, of a type or value those of the class it stands for; none of a
    /// package, whose methods are those of its package objects; refused as `completed` refuses.
    pub fn declared_method(&mut self, s: Option<SymbolId>, name: String) -> Fallible<Vec<SymbolId>> {
        let Some(s) = s else { return Ok(Vec::new()) };
        self.completed(s)?;
        if self.u.symbol(s).kind == Kind::Package {
            return Ok(Vec::new());
        }
        let class = match self.u.is_class(s) || self.u.is_module(s) {
            true => Some(s),
            false => {
                let info = self.declaring_info(s, "methods");
                self.reflect().declaring_class(info)
            }
        };
        Ok(class.map(|c| self.reflect().declared_methods(c, &name)).unwrap_or_default())
    }

    pub fn root(&self) -> SymbolId {
        self.u.root()
    }

    pub fn any_ref_alias(&mut self) -> Fallible<SymbolId> {
        let aliases = self.u.package(nme::SCALA).and_then(|p| self.u.decl(p, tpnme::ANY_REF).ok());
        let alias = aliases.into_iter().flatten().find(|&a| self.u.symbol(a).kind == Kind::Type);
        alias.ok_or(Refusal::gap("a library without scala.AnyRef"))
    }

    pub fn predef_class_of(&mut self) -> Fallible<SymbolId> {
        let predef = self.u.package(nme::SCALA).and_then(|p| self.u.module_class_in(p, tpnme::PREDEF));
        let class_of = predef.and_then(|c| self.u.decl(c, nme::CLASS_OF).ok()?.first().copied());
        class_of.ok_or(Refusal::gap("a library without scala.Predef.classOf"))
    }

    /// The owner of `s`, the empty package for a definition at the root, the macro owner for one
    /// in a macro argument.
    pub fn owner_of(&mut self, s: SymbolId) -> Option<SymbolId> {
        match self.u.symbol(s).owner {
            Some(o) if o == self.u.root() && self.u.symbol(s).kind != Kind::Package => {
                Some(self.empty_package())
            }
            owner => owner.map(|o| self.spliced_owner(s, o)),
        }
    }

    pub fn name(&self, s: SymbolId) -> String {
        let name = self.u.symbol(s).name.to_string();
        match name.is_empty() {
            true if s == self.u.root() => nme::ROOT.into(),
            true => nme::EMPTY_PACKAGE.into(),
            false => name,
        }
    }

    /// The names of `s`'s enclosing classes and packages and `s`, joined by `.`, with a `_$` for
    /// each term or type member between `s` and its enclosing class, the macro owner too
    /// (dotty's `fullName`).
    pub fn full_name(&mut self, s: SymbolId) -> String {
        let Some(owner) = self.u.symbol(s).owner else { return self.name(s) };
        let mut encl = self.spliced_owner(s, owner);
        let mut filler = String::new();
        while !matches!(self.u.symbol(encl).kind, Kind::Class | Kind::Package) {
            let Some(o) = self.u.symbol(encl).owner else { break };
            encl = self.spliced_owner(encl, o);
            filler.push_str(names::name_kinds::TERM_FILLER);
        }

        let name = self.u.symbol(s).name.to_string();
        match encl == self.u.root()
            || self.u.symbol(encl).name.is_empty()
            || self.u.symbol(encl).name == nme::EMPTY_PACKAGE
        {
            true => format!("{filler}{name}"),
            false => format!("{}.{filler}{name}", self.full_name(encl)),
        }
    }

    /// The info of `s` (`Symbol.info`), refused as `completed` refuses.
    pub fn info(&mut self, s: SymbolId) -> Fallible<TypeId> {
        self.completed(s)?;
        let info = self.u.info(s);
        let info = typer::effective_constructor_info(&mut self.u, s, info, None);
        Ok(self.as_dotty_info(s, info))
    }

    /// The kind of `s` as the overlay numbers it, `-1` for another.
    pub fn symbol_kind(&self, s: SymbolId) -> i32 {
        let kind = self.u.symbol(s).kind;
        let kinds =
            [Kind::Package, Kind::Class, Kind::Type, Kind::TypeParam, Kind::Param, Kind::Val, Kind::Def];
        kinds.iter().position(|&k| k == kind).map_or(-1, |n| n as i32)
    }

    pub fn module_class(&mut self, s: SymbolId) -> Option<SymbolId> {
        match self.u.symbol(s).kind {
            _ if Some(s) == self.made.root_package => Some(self.u.root()),
            Kind::Package => Some(s),
            _ if self.u.is_module_class(s) => Some(s),
            _ if self.u.is_module(s) => self.u.module_class(s),
            _ => None,
        }
    }
}

/// Symbol `name` of `kind` with `flags`, owned by `owner` but none of its declarations, the kind
/// of its name as its spelling suggests.
pub fn local(u: &mut Universe, name: &str, kind: Kind, owner: SymbolId, flags: Flags) -> SymbolId {
    let s = u.define(Symbol {
        name: name.to_owned(),
        kind,
        owner: None,
        flags,
        target: None,
        is_extern: false,
        name_kind: syntax::names::spelled_name_kind(name),
        decls: Vec::new(),
        tree: None,
    });
    u.set_owner(s, owner);
    s
}
