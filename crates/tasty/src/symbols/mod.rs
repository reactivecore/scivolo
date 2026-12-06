//! The symbols of a library: packages known up front, each top-level file's classes and members
//! entered when a name it defines is first looked up.

mod aligned;
mod annotations;
mod any_members;
mod arena;
mod base_types;
mod bodies;
mod builtin;
mod children;
mod class_access;
mod classes;
mod classfiles;
mod companions;
mod context_memo;
mod define;
pub mod defn;
mod encoded_names;
mod enter;
mod entries;
mod erasure_memo;
mod fork;
mod fresh_binders;
mod full_names;
mod function_classes;
mod higher_kinds;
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
mod joined_bases;
mod joint;
mod loaded;
mod lookup;
mod member_info;
mod members;
mod method_clauses;
mod normal_form;
mod opaques;
mod open;
mod origins;
mod overrides;
mod packages;
mod pending;
mod predicates;
mod repeated;
mod resolve;
mod runtime_stubs;
mod same_run;
mod scala2;
mod seen;
mod selves;
mod string_constants;
mod subst_approx;
mod symbol;
mod table;
mod type_params;
mod varargs;
mod variance;
mod wildcard_apply;

use crate::gadt::GadtConstraint;
use crate::library::Library;
use crate::shared::Shared;
use crate::shared_map::{SharedMap, SharedSet};
use crate::subtype::Unions;
use crate::types::{Binder, TypeId, Types};
use crate::{Ast, NodeId};
use names::nme;
use std::io;
use std::sync::{Arc, Mutex};

pub use bodies::BodyInfo;
pub use builtin::{ANY, NOTHING};
pub use classfiles::{JavaSources, Retention, SourceAnnotation, SourceArg, WrittenSignatures, WrittenType};
pub use companions::{module_class_name, module_name};
pub use define::SymbolView;
pub use defn::Defn;
pub use encoded_names::{decode, encode};
pub use function_classes::MAX_IMPLEMENTED_ARITY;
pub use jdk::{defined_name, defined_nested_name, jdk_name, jdk_nested_name, jdk_type_param};
pub use lookup::LookupName;
pub use origins::ClassOrigin;
pub use packages::{PACKAGE_TABLE, package_table, package_table_version};
pub use predicates::is_package_object_name;
pub use symbol::{FileId, Flags, Kind, Symbol, SymbolId};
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
    /// The type lowering gives each symbol whose type it changes, such as a trait constructor
    /// without parameters (dotty's denotation after `Mixin`); other views keep the declared one.
    lowered_infos: SharedMap<SymbolId, TypeId>,
    /// The kind, flags and name of each symbol whose kind, flags or name lowering changes, such
    /// as a library trait's parameter made its accessor, as typing has them while lowering and
    /// the reverse.
    other_phase: SharedMap<SymbolId, define::OtherPhase>,
    /// Which types, kinds, flags and members the symbols have.
    view: SymbolView,
    /// The class and package members entered in the `Transforms` view or later.
    transformed: SharedSet<SymbolId>,
    /// The declarations with the transforms' members of each owner they are hidden from while
    /// typing.
    typer_hidden: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The GADT constraint of the cases being typed (ADR 0119).
    gadt: GadtConstraint,
    parents: SharedMap<SymbolId, Vec<TypeId>>,
    linearizations: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The type of `this` of each class `this_type` was asked for.
    this_types: SharedMap<SymbolId, TypeId>,
    /// The base types found, by type and base class.
    base_types: context_memo::ContextMemo<(TypeId, SymbolId), Option<TypeId>>,
    /// The types of members as seen from prefixes, by prefix and member.
    member_infos: context_memo::ContextMemo<(TypeId, SymbolId), TypeId>,
    /// The prefixes and type members whose refinements `member_info` is looking up.
    refining: Vec<(TypeId, SymbolId)>,
    /// What type symbols stand for through prefixes, by symbol and prefix.
    meanings: context_memo::ContextMemo<(SymbolId, Option<TypeId>), crate::subtype::Meaning>,
    /// The type parameters of each class and method that declares some, in order.
    declared_type_params: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The abstract methods and values among the symbols defined outside TASTy.
    deferred: SharedSet<SymbolId>,
    /// The classes defined outside TASTy that have initialization code.
    with_inits: SharedSet<SymbolId>,
    /// Whether the compilation targets the JVM.
    jvm_target: bool,
    /// Whether only the TASTy of the sources is written.
    tasty_only: bool,
    /// The parameter symbols of the methods of Java sources asked for.
    java_source_params: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The owners lifted local classes had before lifting.
    owners_before_lifting: SharedMap<SymbolId, SymbolId>,
    /// The classes defined outside TASTy in a unit that behaves as the Scala 2 library.
    scala2_classes: SharedSet<SymbolId>,
    /// The methods lifted out of terms into classes.
    lifted: SharedSet<SymbolId>,
    /// The bridges to methods of Scala 2 classes, erased as those.
    scala2_bridges: SharedSet<SymbolId>,
    /// The Java classes of the Scala library entered without TASTy, their objects and objects'
    /// classes.
    java_stubs: SharedSet<SymbolId>,
    /// The JDK whose class files give the JDK classes the library lacks, if one is used.
    jdk: Option<Arc<Mutex<classfile::Jdk>>>,
    /// The JDK class file of each library class `jdk_class_of` was asked for, if it has one.
    jdk_classes: SharedMap<SymbolId, Option<Arc<classfile::ClassInfo>>>,
    /// The packages and names no class file of the JDK or the jars gives a declaration for.
    class_file_misses: SharedSet<(SymbolId, crate::NameId)>,
    /// The Java classes of the jars' class files, by internal name, if they are used.
    java_classes: Option<classfiles::JavaClasses>,
    /// The classes, objects and objects' classes entered from class files.
    classfile_classes: SharedSet<SymbolId>,
    /// The descriptor of each member entered from them.
    classfile_descriptors: SharedMap<SymbolId, String>,
    /// The fields entered from them that are enum constants (`ACC_ENUM`).
    classfile_enum_fields: SharedSet<SymbolId>,
    /// The nullness that annotations give the members entered from them.
    classfile_nullness: SharedMap<SymbolId, classfiles::Nullness>,
    /// The retention of each annotation class entered from them.
    classfile_annotations: SharedMap<SymbolId, classfiles::Retention>,
    /// The internal name of the container class of each `@Repeatable` annotation class of them.
    repeatable_containers: SharedMap<SymbolId, String>,
    /// The signature polymorphic methods entered from them, and each instance at a call of one
    /// with the method it instantiates.
    signature_polymorphic: classfiles::SignaturePolymorphic,
    /// Their elements that have a default value.
    annotation_defaults: SharedSet<SymbolId>,
    /// The library's classes the JDK's class files were asked for the members they lack.
    jdk_member_classes: SharedSet<SymbolId>,
    /// The library's classes that take the parents of their JDK class files (`adjust_for_jdk`).
    jdk_parented: SharedSet<SymbolId>,
    /// The library's classes without an object that the JDK's class files were asked for one.
    jdk_companion_classes: SharedSet<SymbolId>,
    /// The library's members of JDK classes checked against the JDK's class files.
    jdk_checked: SharedSet<SymbolId>,
    /// The given self type of each class whose self type was asked for or set.
    self_types: SharedMap<SymbolId, Option<TypeId>>,
    /// The annotation classes of the symbols defined outside TASTy.
    annotations: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The string literal that is the only argument of each such annotation, by symbol and class.
    annotation_strings: SharedMap<(SymbolId, SymbolId), Vec<Option<String>>>,
    /// The symbol the path that is the first argument of each such annotation of a pickle refers
    /// to, by symbol and class.
    annotation_paths: SharedMap<(SymbolId, SymbolId), SymbolId>,
    /// The `scala.annotation.meta` classes meta-annotating each such annotation, by symbol and
    /// class.
    annotation_metas: SharedMap<(SymbolId, SymbolId), Vec<SymbolId>>,
    /// The class or package `q` of `private[q]` or `protected[q]` of the symbols defined outside
    /// TASTy.
    access_qualifiers: SharedMap<SymbolId, SymbolId>,
    /// The right-hand sides of the opaque types defined outside TASTy.
    opaque_aliases: SharedMap<SymbolId, TypeId>,
    /// The constructor proxy object made for each class outside its owner's declarations.
    constructor_proxies: SharedMap<SymbolId, SymbolId>,
    /// The companion object of each class a block defines beside it, and that class for the
    /// object's class, with the owner of the block.
    block_companions: SharedMap<SymbolId, (SymbolId, SymbolId)>,
    /// Whether those aliases are seen through every prefix (after dotty's `ElimOpaque`).
    opaques_elided: bool,
    /// The symbol whose definition comparisons are made in (dotty's `ctx.owner`), if known.
    comparison_owner: Option<SymbolId>,
    /// How often a result asked for the comparison owner (`read_comparison_owner`).
    owner_reads: u64,
    /// The symbols other than classes and packages whose info was read before it was set, while
    /// `with_placeholder_reads` watches.
    placeholder_reads: Option<Vec<SymbolId>>,
    null_mode: crate::NullMode,
    /// Whether comparisons check a type argument's bounds or a self type.
    checks_bounds_or_self_type: bool,
    /// How many array types `erase` is inside of.
    pub erased_array_depth: u32,
    /// Whether `erase` met an array type of itself.
    pub erasure_exhausted: bool,
    /// How many comparisons succeeded through a reference lifted to an object's `this`.
    opaque_lifts: u64,
    /// Whether the sources compiled are javalib's, whose TASTy classes are then Scala classes.
    javalib_sources: bool,
    /// Whether javalib's members that JDK 17 lacks are left out where only the JDK API's are seen.
    jdk_17_view: bool,
    /// The indices of the jars whose classes stand for the JDK's.
    jdk_jars: std::ops::Range<usize>,
    /// The jar whose classes are compiled in the same run as the sources, if one is.
    same_run_jar: Option<usize>,
    /// The class path entry holding the classes an earlier run compiled from the sources.
    earlier_run_entry: Option<usize>,
    /// Whether the sources are Scala's library.
    compiles_scala_library: bool,
    /// The well-known library symbols entered before the sources that define them (ADR 0145).
    stand_ins: SharedSet<SymbolId>,
    /// How many `resolve` calls are in progress.
    resolving: u32,
    /// The intersections and unions whose base types `base_type` is merging, with the base class.
    merging_bases: SharedSet<(TypeId, SymbolId)>,
    /// How many base type computations were cut short: by the same merge in progress or by
    /// `base_types::MAX_DEPTH`.
    base_type_cuts: u64,
    /// The base class of a cycle through the parents of a source class, until it is reported.
    cyclic_base_class: Option<SymbolId>,
    defn: Defn,
    /// How many binders `fresh_binder` has made.
    binders: u32,
    /// The declared variances of the type lambdas made outside TASTy that declare them.
    lambda_variances: SharedMap<Binder, Vec<i8>>,
    /// The type lambdas made outside TASTy whose variances are structural.
    structural_lambdas: SharedSet<Binder>,
    unions: Unions,
    joint_members: joint::JointMembers,
    /// How many steps comparisons have taken computing atoms and `Nothing`-ness.
    pub subtype_steps: u64,
    /// How many match type reductions are in progress, over all comparisons.
    pub reducing: u32,
    /// How many more reductions the outermost reduction in progress may start.
    pub reductions_left: u32,
    /// Whether a reduction was refused: over a budget, or reaching its own match type again.
    pub reductions_exhausted: bool,
    /// How many `referenced_alias` calls are in progress.
    pub alias_depth: u32,
    /// Whether `referenced_alias` refused to follow an alias, too deep inside others.
    pub aliases_exhausted: bool,
    /// Whether a comparison gave up nested deeper than `subtype::MAX_DEPTH`.
    pub subtypes_exhausted: bool,
    /// The class type parameters, by prefix, whose `wildcard_param_alias` is being computed.
    pub wildcard_aliasing: Vec<(TypeId, SymbolId)>,
    /// How the cases of match types are matched, by the source version of the code at hand.
    pub match_type_rules: crate::MatchTypeRules,
    /// Whether an intersection of two applications of one constructor merges their arguments, by
    /// the source version of the code at hand (dotty's `enablesDistributeAnd`).
    pub distributes_and: bool,
    /// Whether normalized types keep capture-checking annotations: in a capture-checked file
    /// (ADR 0126).
    pub keeps_captures: bool,
    /// Whether `map_type` is dealiasing a type constructor to see if it is an eta-expansion.
    pub following_eta_alias: bool,
    /// Whether `erase` erases as Scala 2 does, for the signature of a Scala 2 symbol.
    scala2_erasure: bool,
    /// Whether `erase` erases a union to Scala.js's pseudo-union, for the type of a Scala 2
    /// symbol rather than a signature (dotty's `isSymbol && sourceLanguage.isScala2`).
    pseudo_unions: bool,
    /// Whether the sources are compiled for Scala.js (dotty's `-scalajs`).
    pub scala_js: bool,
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

    /// Whether name `i` of loaded file `file` is of a kind other than `Utf8`.
    pub fn is_derived_name(&self, file: FileId, i: usize) -> bool {
        self.loaded(file).decoded().derived.get(i).copied().unwrap_or_default()
    }

    /// Whether `s` comes from the Scala 2 standard library (dotty's `Scala2x` flag).
    pub fn is_scala2(&self, s: SymbolId) -> bool {
        match self.symbol(s).tree {
            Some((file, _)) => self.loaded(file).scala2,
            None => self.scala2_classes.contains(&s),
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
        self.scala2_classes.insert(c);
    }

    /// Records that method `m` was lifted out of a term into a class.
    pub fn set_lifted(&mut self, m: SymbolId) {
        self.lifted.insert(m);
    }

    /// Whether method `m` was lifted out of a term into a class.
    pub fn is_lifted(&self, m: SymbolId) -> bool {
        self.lifted.contains(&m)
    }

    /// Records that bridge `b` bridges to a method erased as Scala 2 does, so is erased so too
    /// (dotty's bridge of the erased type of the method it overrides).
    pub fn set_scala2_bridge(&mut self, b: SymbolId) {
        self.scala2_bridges.insert(b);
    }

    /// Whether `b` is a bridge `set_scala2_bridge` recorded.
    pub fn is_scala2_bridge(&self, b: SymbolId) -> bool {
        self.scala2_bridges.contains(&b)
    }

    /// Whether `erase` erases as Scala 2 does.
    pub fn scala2_erasure(&self) -> bool {
        self.scala2_erasure
    }

    /// Makes `erase` erase as Scala 2 does if `on`, returning the previous mode.
    pub fn set_scala2_erasure(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.scala2_erasure, on)
    }

    /// Whether `erase` erases a union to Scala.js's pseudo-union.
    pub fn pseudo_unions(&self) -> bool {
        self.pseudo_unions
    }

    /// Makes `erase` erase a union to Scala.js's pseudo-union if `on`, returning the previous
    /// mode.
    pub fn set_pseudo_unions(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.pseudo_unions, on)
    }

    /// The arena of the types decoded so far.
    #[inline]
    pub fn types(&self) -> &Types {
        &self.types
    }

    pub fn intern_type(&mut self, t: crate::Type) -> TypeId {
        self.types.intern(t)
    }

    /// Returns `to`, annotated type `from` with its parent mapped, with `from`'s annotation tree.
    pub fn carry_annotation_tree(&mut self, from: TypeId, to: TypeId) -> TypeId {
        self.types.carry_annotation_tree(from, to)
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
