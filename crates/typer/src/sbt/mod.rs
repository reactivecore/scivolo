// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractDependencies.scala
//   compiler/src/dotty/tools/dotc/transform/Inlining.scala
//! What sbt's Zinc learns of a unit's classes for incremental compilation: the classes each class
//! depends on and the names it uses (dotty's `ExtractDependencies`, with the inline expansions
//! `Inlining` adds).

mod api;
mod collect;
mod needs_inlining;
mod recorder;
mod type_deps;
mod zinc_names;

pub use api::{ClassHashes, ExtractApi, NameHash};

use crate::Typer;
use crate::tpd::TNodeId;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::SymbolId;

/// Why a class depends on another (Zinc's `DependencyContext`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Context {
    /// It refers to a member of the other or names it in a type.
    MemberRef,
    /// It extends the other.
    Inheritance,
    /// A local class or a lambda in it extends the other.
    LocalInheritance,
    /// It passes the other as a type argument to an inline method.
    MacroExpansion,
}

impl Context {
    /// Names the context as Zinc's `DependencyContext` does.
    pub fn zinc_name(self) -> &'static str {
        match self {
            Context::MemberRef => "DependencyByMemberRef",
            Context::Inheritance => "DependencyByInheritance",
            Context::LocalInheritance => "LocalDependencyByInheritance",
            Context::MacroExpansion => "DependencyByMacroExpansion",
        }
    }
}

/// A dependency of class `from` on class `on` of the run's sources, each by the name Zinc knows it
/// (`p.O$.C`).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ClassDependency {
    pub from: String,
    pub context: Context,
    pub on: String,
}

/// A dependency of class `from` of the unit's file `source` (an index) on a class of the class
/// path, by its binary name, read from file `origin.1` of class path entry `origin.0`; `None` for
/// the JDK's.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct BinaryDependency {
    pub source: usize,
    pub from: String,
    pub context: Context,
    pub binary: String,
    pub origin: Option<(usize, String)>,
}

/// A name class `class` uses; `sealed` if a match on a sealed class of that name also depends on
/// its children (Zinc's `UseScope.PatMatTarget`).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct UsedName {
    pub class: String,
    pub name: String,
    pub sealed: bool,
}

/// What Zinc learns of a unit's dependencies, sorted, and of its classes' APIs.
#[derive(Default, Debug)]
pub struct Dependencies {
    pub classes: Vec<ClassDependency>,
    pub binaries: Vec<BinaryDependency>,
    pub used: Vec<UsedName>,
    pub apis: Vec<ClassHashes>,
}

impl Dependencies {
    /// Adds what Zinc learns of another run over other files, as dotty's runs tell one callback.
    pub fn merge(&mut self, other: Dependencies) {
        self.classes.extend(other.classes);
        self.binaries.extend(other.binaries);
        self.used.extend(other.used);
        self.apis.extend(other.apis);
        self.classes.sort();
        self.classes.dedup();
        self.binaries.sort();
        self.binaries.dedup();
        self.used.sort();
        self.used.dedup();
    }
}

/// A mirror the typer synthesized for class `class`, the sum mirror if `sum`, owned by `owner` at
/// `at`.
#[derive(Clone, Copy, Debug)]
pub struct MirrorUse {
    pub owner: SymbolId,
    pub at: syntax::ast::Span,
    pub class: SymbolId,
    pub sum: bool,
}

/// The names and classes one class uses (dotty's `FoundDepsInClass`): each name with whether a
/// match depends on the children of its sealed class.
#[derive(Default)]
struct Found {
    names: FxHashMap<(String, bool), bool>,
    classes: FxHashSet<(SymbolId, Context)>,
}

/// Extracts the dependencies of the typed files of a unit: once before synthetic members and
/// inline expansion (dotty's `ExtractDependencies` after typer), once over the inline expansions
/// after (dotty's `Inlining`). A dependency belongs to the closest enclosing class that is not
/// local; one outside any class to the last top-level class of its file.
///
/// A synthesized `Mirror` adds a dependency on its class, as dotty's `Synthesizer` records it.
#[derive(Default)]
pub struct ExtractDependencies {
    found: FxHashMap<SymbolId, Found>,
    /// Each class the unit's files define, with the index of its file.
    run_classes: FxHashMap<SymbolId, usize>,
    /// The class the dependencies outside any class of each file belong to.
    responsible: FxHashMap<usize, SymbolId>,
    /// The files whose inline expansions dotty's `Inlining` phase records.
    inlining: FxHashSet<usize>,
}

impl ExtractDependencies {
    /// Records the dependencies of typed files `files` of the unit `typer` typed.
    pub fn typed(&mut self, typer: &mut Typer, files: &[TNodeId]) {
        for &f in files {
            let file = typer.file_of(typer.tpd.span(f));
            self.enter_classes(typer, f, file);
            if typer.files.is_left_out(file) {
                continue;
            }
            self.collect(typer, f, file, collect::Pass::Typed);
            if needs_inlining::needs_inlining(typer, f) {
                self.inlining.insert(file);
            }
        }
        for m in std::mem::take(&mut typer.mirrors) {
            let file = typer.file_of(m.at);
            self.add_mirror(typer.u, (m.owner, file), m);
        }
    }

    /// Records the dependencies of the inline expansions in files `files` that refer to an inline
    /// definition outside the expansions typing made (dotty's `ExtractInlineDependenciesCollector`,
    /// which runs where `PostTyper` finds such a reference).
    pub fn inlined(&mut self, typer: &mut Typer, files: &[TNodeId]) {
        for &f in files {
            let file = typer.file_of(typer.tpd.span(f));
            if self.inlining.contains(&file) {
                self.collect(typer, f, file, collect::Pass::Inlined);
            }
        }
    }

    /// Forgets the names and classes classes `classes` use, of files left out of the unit.
    pub fn forget(&mut self, classes: &FxHashSet<SymbolId>) {
        self.found.retain(|c, _| !classes.contains(c));
    }

    /// Ends the extraction with what Zinc is told.
    pub fn finish(self, typer: &mut Typer) -> Dependencies {
        self.dependencies(typer.u)
    }
}

/// Removes the API hashes of classes `classes` from `apis`.
pub fn forget_apis(u: &tasty::Universe, apis: &mut Vec<ClassHashes>, classes: &FxHashSet<SymbolId>) {
    let names: FxHashSet<String> = classes.iter().map(|&c| zinc_names::class_name(u, c)).collect();
    apis.retain(|a| !names.contains(&a.name));
}
