//! The symbols of a library: packages known up front, each top-level file's classes and members
//! entered when a name it defines is first looked up.

mod aligned;
mod annotated_types;
mod annotations;
mod any_members;
mod arena;
mod base_types;
mod bodies;
mod budgets;
mod builtin;
mod children;
mod class_access;
mod classes;
mod classfiles;
mod companions;
mod completed_bases;
mod context_memo;
mod define;
mod definition_points;
pub mod defn;
mod encoded_names;
mod enter;
mod entries;
mod erasure_memo;
mod fork;
mod fresh_binders;
mod full_names;
mod function_classes;
pub mod higher_kinds;
mod impure_functions;
mod info;
mod inits;
mod java_nulls;
mod java_params;
mod java_strings;
mod java_stubs;
mod java_wildcards;
mod jdk;
mod jdk_declarations;
mod jdk_declared_types;
mod joined_bases;
mod joint;
mod loaded;
mod lookup;
mod member_info;
mod members;
mod method_clauses;
mod modes;
mod normal_form;
mod opaques;
mod open;
mod origins;
mod outside;
mod overrides;
mod packages;
mod param_args;
mod pending;
mod predicates;
mod profile;
mod refined_variances;
mod repeated;
mod resolve;
mod runtime_stubs;
mod same_run;
mod scala2;
mod seen;
mod selves;
mod stable_paths;
mod string_constants;
mod subst_approx;
mod super_accessors;
mod symbol;
mod table;
mod type_params;
mod unresolved;
mod varargs;
mod variance;
mod wildcard_apply;

use crate::gadt::GadtConstraint;
use crate::library::Library;
use crate::shared::Shared;
use crate::shared_map::{SharedMap, SharedSet};
use crate::subtype::Unions;
use crate::types::{NameId, TypeId, Types};
use crate::{Ast, NodeId};
use names::nme;
use std::io;
use std::sync::Arc;

pub use bodies::BodyInfo;
pub use budgets::{BETAS_TOO_DEEP, Budgets};
pub use builtin::{ANY, NOTHING};
pub use classfiles::{
    JavaClassAccess, JavaSources, NEWER_API, NEWER_PARENTS, NestedClass, NewerApi, PackageFiles, Retention,
    SourceAnnotation, SourceArg, WrittenSignatures, WrittenType, descriptor_erasure,
};
pub use companions::{module_class_name, module_name};
pub use define::SymbolView;
pub use defn::Defn;
pub use encoded_names::{decode, encode};
pub use function_classes::MAX_IMPLEMENTED_ARITY;
pub use jdk::{defined_name, defined_nested_name, jdk_name, jdk_nested_name, jdk_type_param};
pub use lookup::LookupName;
pub use modes::{Modes, SourceLanguage};
pub use origins::ClassOrigin;
pub use packages::{PACKAGE_TABLE, package_table, package_table_version};
pub use predicates::is_package_object_name;
pub use profile::{Counters, Place, Profile, ProfileRow};
pub use symbol::{FileId, Flags, Kind, NameKind, Symbol, SymbolId};
pub use table::{SYMBOL_TABLE_VERSION, symbol_table};

pub struct Universe {
    library: Arc<Library>,
    symbols: arena::Symbols,
    packages: SharedMap<String, SymbolId>,
    /// Per package, the files not loaded yet: the file name without `.tasty`, and its path.
    pending: SharedMap<SymbolId, Vec<(String, String)>>,
    pending_stems: pending::Stems,
    /// Per package, its package objects' classes, with the generation and number of
    /// declarations they were found at.
    package_objects: SharedMap<SymbolId, ((u64, usize), Vec<SymbolId>)>,
    files: Shared<Vec<Arc<loaded::Loaded>>>,
    /// The symbol each definition tree defines.
    by_tree: SharedMap<(FileId, NodeId), SymbolId>,
    /// Per owner whose declarations were looked up by name, its declarations by name.
    by_name: SharedMap<SymbolId, rustc_hash::FxHashMap<crate::NameId, Vec<SymbolId>>>,
    /// The symbol each `TypeRef` or `TermRef` resolved to.
    resolved: SharedMap<TypeId, SymbolId>,
    generation: u64,
    erasures: erasure_memo::ErasureMemo,
    /// The owners that are or were the owner of a declaration with a run-time name (`target`).
    targeted: SharedSet<SymbolId>,
    types: Types,
    /// The declared type of each symbol whose type was asked for.
    infos: SharedMap<SymbolId, TypeId>,
    /// The type under explicit nulls of each symbol whose type was asked for in that mode.
    nullified_infos: SharedMap<SymbolId, TypeId>,
    /// What lowering gives symbols apart from typing, and the view they are seen in.
    phases: define::PhaseViews,
    /// The GADT constraint of the cases being typed (ADR 0119).
    gadt: GadtConstraint,
    parents: SharedMap<SymbolId, Vec<TypeId>>,
    linearizations: completed_bases::Linearizations,
    /// The type of `this` of each class `this_type` was asked for.
    this_types: SharedMap<SymbolId, TypeId>,
    /// The base types found, by type and base class.
    base_types: context_memo::ContextMemo<(TypeId, SymbolId), Option<TypeId>>,
    /// The types of members as seen from prefixes, by prefix and member.
    member_infos: context_memo::ContextMemo<(TypeId, SymbolId), TypeId>,
    /// The infos refinements give members, by prefix, name and whether the member is a type.
    refinements: context_memo::ContextMemo<(TypeId, (NameId, bool)), Option<TypeId>>,
    /// The prefixes and type members whose refinements `member_info` is looking up.
    refining: Vec<(TypeId, SymbolId)>,
    /// The prefixes and type members whose meanings meet a refinement's bounds with their own.
    meeting: Vec<(TypeId, SymbolId)>,
    /// How many meets of type bounds as member lookups do are in progress.
    pending_meets: usize,
    /// What type symbols stand for through prefixes, by symbol and prefix.
    meanings: context_memo::ContextMemo<(SymbolId, Option<TypeId>), crate::subtype::Meaning>,
    /// The type parameters of each class and method that declares some, in order.
    declared_type_params: SharedMap<SymbolId, Vec<SymbolId>>,
    outside: outside::OutsideFacts,
    /// The settings the computations run under.
    pub modes: Modes,
    /// The state of the loaders of class files and the Java stubs.
    loaders: classfiles::Loaders,
    /// The given self type of each class whose self type was asked for or set.
    self_types: SharedMap<SymbolId, Option<TypeId>>,
    /// The annotations and access qualifiers of the symbols defined outside TASTy.
    annotations: annotations::Annotations,
    made_companions: companions::MadeCompanions,
    dependencies: context_memo::Dependencies,
    /// The counters and refusals of the bounded computations.
    pub budgets: Budgets,
    /// The counters of the run and, if it is profiled, the self time of its places.
    pub profile: Profile,
    /// The roles of the JDK's, same-run and earlier-run class path entries.
    class_path: origins::ClassPathRoles,
    /// The well-known library symbols entered before the sources that define them (ADR 0145).
    stand_ins: SharedSet<SymbolId>,
    /// How many `resolve` calls are in progress.
    resolving: u32,
    /// The abstract types and aliases whose owners of members are being found (`symbol_owner`).
    resolving_bounds: Vec<SymbolId>,
    /// The members of packages referred to that no class path entry defines.
    unresolved: SharedSet<(TypeId, NameId)>,
    /// The intersections and unions whose base types `base_type` is merging, with the base class.
    merging_bases: SharedSet<(TypeId, SymbolId)>,
    /// The base class of a cycle through the parents of a source class, until it is reported.
    cyclic_base_class: Option<SymbolId>,
    defn: Defn,
    /// How many binders `fresh_binder` has made.
    binders: u32,
    unions: Unions,
    joint_members: joint::JointMembers,
    /// How many match type reductions are in progress, over all comparisons.
    pub reducing: u32,
    /// The class type parameters, by prefix, whose `wildcard_param_alias` is being computed.
    pub wildcard_aliasing: Vec<(TypeId, SymbolId)>,
    /// The source classes whose parents are being typed (dotty's `TempClassInfo`).
    pub completing_parents: Vec<SymbolId>,
    /// The children of the sealed classes defined in source that the typer recorded.
    source_children: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The sealed classes whose children a disjointness proof or a sum mirror used (dotty's
    /// `ChildrenQueried`).
    children_queried: SharedSet<SymbolId>,
    /// How many units the typer typed into the universe.
    typed_units: u32,
    /// The super accessors pickling made for each source class, outside its declarations.
    super_accessors: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The values the run's trees use as paths (dotty's `StableRealizable` of `realizability`).
    stable_paths: stable_paths::StablePaths,
}

const _: () = {
    const fn send_sync<T: Send + Sync>() {}
    send_sync::<Universe>();
};

#[derive(Debug)]
pub enum Error {
    Io(String, io::Error),
    Corrupt(String, crate::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(path, e) => write!(f, "{path}: {e}"),
            Error::Corrupt(path, e) => write!(f, "{path}: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl Universe {
    pub fn root(&self) -> SymbolId {
        SymbolId(0)
    }

    /// Gets the GADT constraint.
    pub fn gadt(&self) -> &GadtConstraint {
        &self.gadt
    }

    /// Gets the GADT constraint to change it.
    pub fn gadt_mut(&mut self) -> &mut GadtConstraint {
        &mut self.gadt
    }

    #[inline]
    pub fn symbol(&self, id: SymbolId) -> &Symbol {
        self.symbols.get(id)
    }

    /// The id of the next symbol defined.
    #[inline]
    pub fn next_symbol(&self) -> SymbolId {
        self.symbols.next_id()
    }

    /// The package of qualified name `name`, e.g. `scala.collection`, if the library has it.
    pub fn package(&self, name: &str) -> Option<SymbolId> {
        self.packages.get(name).copied()
    }

    /// The names of `s` and its owners up to its package, joined by `$`, an object's without its
    /// `$` and a `_$` for each term between it and its enclosing class (dotty's
    /// `fullNameSeparated(ExpandPrefixName)`).
    pub fn expanded_prefix(&self, s: SymbolId) -> String {
        let sym = self.symbol(s);
        let mut name = module_name(&sym.name).unwrap_or(&sym.name).to_owned();
        let mut owner = sym.owner;
        while let Some(o) = owner.filter(|&o| self.symbol(o).kind.is_term()) {
            name.insert_str(0, "_$");
            owner = self.symbol(o).owner;
        }
        match owner {
            Some(o) if self.symbol(o).kind == Kind::Package => match self.full_name(o).as_str() {
                "" | nme::EMPTY_PACKAGE => name.to_owned(),
                package => format!("{}${name}", package.replace('.', "$")),
            },
            Some(o) => format!("{}${name}", self.expanded_prefix(o)),
            None => name.to_owned(),
        }
    }

    /// How many files are loaded.
    pub fn loaded_files(&self) -> usize {
        self.files.next_id() as usize
    }

    /// The trees and the names, shown as text, of loaded file `file`, decoded on first use.
    pub fn file(&self, file: FileId) -> (&Ast, &[String]) {
        let f = self.loaded(file).decoded();
        (&f.ast, &f.names)
    }

    /// Whether `s` comes from the Scala 2 standard library (dotty's `Scala2x` flag).
    pub fn is_scala2(&self, s: SymbolId) -> bool {
        match self.symbol(s).tree {
            Some((file, _)) => self.loaded(file).scala2,
            None => self.outside.scala2_classes.contains(&s),
        }
    }

    /// Reads the minor TASTy version of file `file`, that of the Scala 3 compiler that wrote it.
    pub fn tasty_minor(&self, file: FileId) -> Option<u64> {
        crate::Header::parse(&self.loaded(file).bytes).ok().map(|h| h.minor)
    }

    /// Whether `s` comes from TASTy written before Scala 3.4 (dotty's
    /// `methCompiledBeforeDeprecation`).
    pub fn compiled_before_3_4(&self, s: SymbolId) -> bool {
        self.symbol(s).tree.and_then(|(file, _)| self.tasty_minor(file)).is_some_and(|m| m < 4)
    }

    /// Records that class `c`, defined outside TASTy, behaves as the Scala 2 library's.
    pub fn set_scala2(&mut self, c: SymbolId) {
        self.outside.scala2_classes.insert(c);
    }

    /// Records that method `m` was lifted out of a term into a class.
    pub fn set_lifted(&mut self, m: SymbolId) {
        self.phases.lifted.insert(m);
    }

    /// Whether method `m` was lifted out of a term into a class.
    pub fn is_lifted(&self, m: SymbolId) -> bool {
        self.phases.lifted.contains(&m)
    }

    /// Records that bridge or mixin forwarder `b` stands for a method of language `language` other
    /// than Scala 3, so is erased by its rules (dotty's bridge of the erased type of the method it
    /// overrides, a forwarder keeping a Java method's `JavaDefined`).
    pub fn set_bridge_language(&mut self, b: SymbolId, language: SourceLanguage) {
        self.outside.bridge_languages.insert(b, language);
    }

    /// Gives the language `set_bridge_language` recorded for bridge or forwarder `b`.
    pub fn bridge_language(&self, b: SymbolId) -> Option<SourceLanguage> {
        self.outside.bridge_languages.get(&b).copied()
    }

    /// Whether `erase` erases as Scala 2 does.
    pub fn scala2_erasure(&self) -> bool {
        matches!(self.modes.erasure, SourceLanguage::Scala2 | SourceLanguage::Scala2Pickle)
    }

    /// Makes `erase` follow the rules of `language`, returning the previous one.
    pub fn set_erasure_language(&mut self, language: SourceLanguage) -> SourceLanguage {
        std::mem::replace(&mut self.modes.erasure, language)
    }

    /// Whether `erase` erases a union to Scala.js's pseudo-union.
    pub fn pseudo_unions(&self) -> bool {
        self.modes.pseudo_unions
    }

    /// Makes `erase` erase a union to Scala.js's pseudo-union if `on`, returning the previous
    /// mode.
    pub fn set_pseudo_unions(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.modes.pseudo_unions, on)
    }

    /// The arena of the types decoded so far.
    #[inline]
    pub fn types(&self) -> &Types {
        &self.types
    }

    pub fn intern_type(&mut self, t: crate::Type) -> TypeId {
        self.types.intern(t)
    }

    /// The id of name `text` in the name table of the types.
    pub fn intern_name(&mut self, text: &str) -> crate::NameId {
        self.types.intern_name(text)
    }

    /// Interns type list `list` in the types' list table.
    pub fn intern_types(&mut self, list: &[TypeId]) -> crate::TypeList {
        self.types.intern_types(list)
    }

    /// Interns parameter list `list` in the types' parameter table.
    pub fn intern_params(&mut self, list: &[(crate::NameId, TypeId)]) -> crate::ParamList {
        self.types.intern_params(list)
    }

    /// Interns `tycon[args]`.
    pub fn intern_applied(&mut self, tycon: TypeId, args: &[TypeId]) -> TypeId {
        self.types.intern_applied(tycon, args)
    }

    /// Interns the method type of binder `binder`, parameters `params` and result `result`.
    pub fn intern_method(
        &mut self,
        binder: crate::Binder,
        params: &[(crate::NameId, TypeId)],
        result: TypeId,
        implicit: bool,
        contextual: bool,
    ) -> TypeId {
        self.types.intern_method(binder, params, result, implicit, contextual)
    }

    /// Interns the polymorphic type of binder `binder`, type parameters `params` and `result`.
    pub fn intern_poly(
        &mut self,
        binder: crate::Binder,
        params: &[(crate::NameId, TypeId)],
        result: TypeId,
    ) -> TypeId {
        self.types.intern_poly(binder, params, result)
    }

    /// Interns the type lambda of binder `binder`, parameters `params` and body `result`.
    pub fn intern_lambda(
        &mut self,
        binder: crate::Binder,
        params: &[(crate::NameId, TypeId)],
        result: TypeId,
    ) -> TypeId {
        self.types.intern_lambda(binder, params, result)
    }

    /// Interns `scrutinee match { cases } <: bound`.
    pub fn intern_match(&mut self, bound: TypeId, scrutinee: TypeId, cases: &[TypeId]) -> TypeId {
        self.types.intern_match(bound, scrutinee, cases)
    }

    /// The name of symbol `s`, interned.
    pub fn interned_name(&mut self, s: SymbolId) -> crate::NameId {
        self.types.intern_name(&self.symbols.get(s).name)
    }

    /// The constant type of string `text`.
    pub fn str_type(&mut self, text: &str) -> TypeId {
        let s = self.types.intern_name(text);
        self.types.intern(crate::Type::Str(s))
    }

    /// The unions built so far and the atoms of unions.
    pub fn unions(&mut self) -> &mut Unions {
        &mut self.unions
    }
}
