// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//! The typer's side of script symbols: their dotty flags, what completes their infos, their
//! annotations; and the TASTy modifiers the universe keeps for them.

use crate::ctx::Ctx;
use crate::namer::completion_cycles::{Computed, Cycle};
use crate::namer::native_methods::AwaitingAnnotations;
use crate::tpd::TNodeId;
use rustc_hash::FxHashMap;
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{NodeId, Span};
use syntax::names::Names;
use tasty::tags as t;
use tasty::{Binder, FileId, Flags, Kind, Symbol, SymbolId, TypeId, Universe};

/// The file of the binders of `Symbols::fresh_binder`.
pub const SCRIPT_BINDERS: FileId = FileId(u32::MAX);

/// How far the info of a script symbol is known (dotty's completers).
#[derive(Clone, Copy, Debug)]
pub enum Completion {
    /// Its definition `tree` is still to be typed in context `ctx`.
    Pending {
        tree: NodeId,
        ctx: Ctx,
    },
    /// Its definition is being typed.
    Completing(NodeId),
    Done,
}

/// A type definition entered but not typed yet, typed when first needed (dotty's
/// `TypeDefCompleter`): its tree and the context to type it in.
#[derive(Clone, Copy)]
pub enum PendingType {
    /// A type parameter of a class or method: `A` in `class S[A <: B, B]`.
    Param(NodeId, Ctx),
    /// A parameter of a type lambda: `A` in `[A <: B, B] =>> Int`.
    LambdaParam(NodeId, Ctx),
    /// A type member of a refinement: `F` in `N { type F <: G; type G }`.
    Refinement(NodeId, Ctx),
}

/// An export forwarder made while the type member it forwards to was being completed, whose info
/// is made again from `target`, the member seen from `path`, once that is done.
#[derive(Clone, Copy)]
pub struct LateForwarder {
    pub forwarder: SymbolId,
    pub path: TypeId,
    pub target: TypeId,
    /// The span of the export selector that defines the forwarder.
    pub span: Span,
}

#[derive(Clone, Default)]
pub struct Syms {
    pub flags: FxHashMap<SymbolId, FlagSet>,
    pub completions: FxHashMap<SymbolId, Completion>,
    /// The forwarders waiting for each type member being completed.
    pub late_forwarders: FxHashMap<SymbolId, Vec<LateForwarder>>,
    /// Per package, the definitions of the unit entered with a package object's class name.
    pub package_object_defs: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// The type definitions whose infos are being checked for cycles (dotty's `NoCompleter`).
    pub checking: Vec<SymbolId>,
    /// The type definitions whose type parameters are being completed, before they have an info
    /// (dotty's `completerTypeParams`).
    pub params_completing: Vec<SymbolId>,
    /// The opaque types whose aliases were needed while their right-hand sides were typed
    /// (dotty's opaque `LazyRef` of the class's self type forced early).
    pub forced_opaques: Vec<SymbolId>,
    /// The opaque types reported cyclic, each with the number of typed trees then: a reference
    /// typed later is cyclic too.
    pub cyclic_opaques: Vec<(SymbolId, usize)>,
    /// The type definitions entered but not typed yet.
    pub pending_types: FxHashMap<SymbolId, PendingType>,
    /// The span of the `@main` annotation of each method that has one; the universe keeps the
    /// classes of all annotations.
    pub main_annotations: FxHashMap<SymbolId, Span>,
    /// The annotated declarations whose checks wait for their annotations.
    pub awaiting_annotations: FxHashMap<NodeId, AwaitingAnnotations>,
    /// The annotations of the unit's symbols still to be typed, each with its context.
    pub annotation_trees: Vec<(SymbolId, NodeId, Ctx)>,
    /// The typed tree of each annotation of the unit typed so far, `None` for a wrong one.
    pub typed_annotation_trees: FxHashMap<NodeId, Option<TNodeId>>,
    /// The unit's `@static` members to check, each with its annotation.
    pub static_members: Vec<(SymbolId, NodeId)>,
    /// The typed annotations of the unit's symbols, in order (dotty's `Symbol.annotations`).
    pub annotations: FxHashMap<SymbolId, Vec<TNodeId>>,
    /// The export forwarders of Java members with their targets, which take the annotations of a
    /// Java source's member once they are typed.
    pub java_forwarders: Vec<(SymbolId, SymbolId)>,
    /// The classes read from class files or Java sources whose signatures select from no class of
    /// the run that is not completed (`complete_java_signature_prefixes`).
    pub java_signatures_completed: rustc_hash::FxHashSet<SymbolId>,
    /// The symbol each definition tree defines.
    pub by_tree: FxHashMap<NodeId, SymbolId>,
    /// The definition trees in the order they were entered into `by_tree`.
    entered: Vec<NodeId>,
    /// The definition tree of each method parameter of the unit.
    pub param_trees: FxHashMap<SymbolId, NodeId>,
    /// The definition tree of each member and local of the unit.
    pub def_trees: FxHashMap<SymbolId, NodeId>,
    /// The classes among `def_trees` with their trees, by the index of their file, in the order
    /// they were entered.
    pub class_trees: FxHashMap<usize, Vec<(SymbolId, NodeId)>>,
    /// The original of each symbol an inlined call copied.
    pub copy_origins: FxHashMap<SymbolId, SymbolId>,
    /// The copied sealed classes of sum mirrors, each with the span of its mirror.
    pub copied_sums: Vec<(SymbolId, Span)>,
    /// The witness names of each script type with a context bound companion (dotty's
    /// `WitnessNames` annotation).
    pub witnessed: FxHashMap<SymbolId, Vec<String>>,
    /// The members each script class has for the refinements of its parents.
    pub parent_refinements: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// Whether a script class initializes nothing itself (dotty's `NoInits`).
    pub no_inits: FxHashMap<SymbolId, bool>,
    /// The package a package-level `private` definition is private to (dotty's `privateWithin`).
    pub private_within: FxHashMap<SymbolId, SymbolId>,
    /// The synthetic case-class methods that members of the user replaced, unentered.
    pub retracted: rustc_hash::FxHashSet<SymbolId>,
    /// The private parameter accessors the superclass call passes on to the like-named superclass
    /// parameter (dotty's `SuperParamAlias`), also once lowering an earlier REPL input unentered
    /// them.
    pub super_param_aliases: rustc_hash::FxHashSet<SymbolId>,
    /// The script methods whose result types are known before their bodies are typed: stated or
    /// inherited from an overridden member (dotty's `isCompleted` while typing a body).
    pub declared_results: rustc_hash::FxHashSet<SymbolId>,
    /// dotty's `<special-ops>.throw`, once defined.
    pub throw_method: Option<SymbolId>,
    /// dotty's `scala.<repeated>`, the class of repeated arguments, once defined.
    pub repeated_class: Option<SymbolId>,
    /// dotty's `ImplicitScrutineeTypeRef`, the selector type of `summonFrom`, once defined.
    pub implicit_scrutinee: Option<tasty::TypeId>,
    /// The anonymous methods of closures, their parameters and lifted values, their infos made
    /// fully defined once the unit is typed.
    pub closure_syms: Vec<SymbolId>,
    /// The repeated parameters of script methods, typed `Seq[T]`, with their types as written,
    /// `Seq[T] @Repeated`.
    pub repeated_params: FxHashMap<SymbolId, tasty::TypeId>,
    /// The value parameters of each script method, by clause.
    pub param_clauses: FxHashMap<SymbolId, Vec<Vec<SymbolId>>>,
    /// The primary constructor of each script class.
    pub primary_ctors: FxHashMap<SymbolId, SymbolId>,
    /// The self symbol of each script class that names or types its self.
    pub selves: FxHashMap<SymbolId, SymbolId>,
    /// The self definitions whose types are still to be typed, by class, each with its context.
    pub pending_selves: FxHashMap<SymbolId, (NodeId, Ctx)>,
    /// The result type of each script method as its definition states it, before its type
    /// parameters become parameter references of its info.
    pub def_results: FxHashMap<SymbolId, tasty::TypeId>,
    /// The script symbols whose units ended before their infos were complete.
    pub incomplete: rustc_hash::FxHashSet<SymbolId>,
    /// The definition whose info the tree being typed needed while it was being computed.
    pub cycle: Option<Cycle>,
    /// The definitions whose infos are being computed, the innermost last.
    pub completing: Vec<Computed>,
    /// The innermost tree being typed in the definition being completed.
    pub naming: Option<NodeId>,
    pub uniques: crate::typer::unique_names::UniqueOrder,
    binders: u32,
}

impl Syms {
    /// Defines script symbol `name` of `kind` with dotty flags `flags` in `owner`, the kind of its
    /// name as `names`, those of the unit, record it.
    pub fn define(
        &mut self,
        u: &mut Universe,
        names: &Names,
        name: &str,
        kind: Kind,
        owner: SymbolId,
        flags: FlagSet,
    ) -> SymbolId {
        let is_term = !kind.is_type();
        let s = u.define(Symbol {
            name: name.to_owned(),
            kind,
            owner: Some(owner),
            flags: pickled(flags, is_term),
            target: None,
            is_extern: false,
            name_kind: names.name_kind(name),
            decls: Vec::new(),
            tree: None,
        });
        u.set_deferred(s, is_term && flags.is(f::DEFERRED));
        self.flags.insert(s, flags);
        s
    }

    /// Gives script symbol `s` dotty flags `flags`.
    pub fn set_flags(&mut self, u: &mut Universe, s: SymbolId, flags: FlagSet) {
        let is_term = !u.is_type_symbol(s);
        u.set_flags(s, pickled(flags, is_term));
        u.set_deferred(s, is_term && flags.is(f::DEFERRED));
        self.flags.insert(s, flags);
    }

    /// Drops what refers to the trees of the unit just typed; its symbols count as completed, those
    /// not completed as incomplete, the infos of the non-classes among them erroneous.
    pub fn end_unit(&mut self, u: &mut Universe) {
        let error = u.intern_type(tasty::Type::Error);
        for (s, c) in self.completions.drain() {
            if !matches!(c, Completion::Done) {
                self.incomplete.insert(s);
                if u.symbol(s).kind != Kind::Class {
                    u.set_info(s, error);
                }
            }
        }
        self.completing.clear();
        self.by_tree.clear();
        self.entered.clear();
        self.param_trees.clear();
        self.pending_selves.clear();
        self.pending_types.clear();
        self.def_trees.clear();
        u.clear_definition_points();
        self.class_trees.clear();
        self.closure_syms.clear();
        self.annotation_trees.clear();
        self.typed_annotation_trees.clear();
        self.static_members.clear();
        self.annotations.clear();
    }

    /// Records that `tree` defines `s`, and gives the symbol it defined before.
    pub fn enter_tree(&mut self, tree: NodeId, s: SymbolId) -> Option<SymbolId> {
        self.entered.push(tree);
        self.by_tree.insert(tree, s)
    }

    /// Counts the definition trees entered so far, for `entered_since`.
    pub fn entered(&self) -> usize {
        self.entered.len()
    }

    /// Lists the definition trees entered since `entered` gave `mark`.
    pub fn entered_since(&self, mark: usize) -> &[NodeId] {
        self.entered.get(mark..).unwrap_or_default()
    }

    /// Whether `s` is defined by the script.
    pub fn is_script(&self, s: SymbolId) -> bool {
        self.flags.contains_key(&s)
    }

    /// The dotty flags of script symbol `s`; none for a symbol from TASTy.
    pub fn flags_of(&self, s: SymbolId) -> FlagSet {
        self.flags.get(&s).copied().unwrap_or_default()
    }

    /// Names `sym` as dotty's messages do, by its kind and name: `trait T`, `object O`, `method f`,
    /// `constructor C`, `parameter x`, `lazy value v`, `given instance g`, `package p`.
    pub fn described(&self, u: &Universe, sym: SymbolId) -> String {
        let s = u.symbol(sym);
        let flags = self.flags_of(sym);
        if let Some(name) = tasty::module_name(&s.name).filter(|_| u.is_module_class(sym)) {
            return format!("object {name}");
        }
        if s.name == names::nme::CONSTRUCTOR
            && let Some(owner) = s.owner
        {
            return format!("constructor {}", u.symbol(owner).name);
        }
        let kind = match s.kind {
            Kind::Param if s.owner.is_some_and(|o| u.symbol(o).kind == Kind::Def) => "parameter",
            _ if s.kind.is_term() && (flags.is(f::GIVEN) || s.flags.has(t::GIVEN)) => "given instance",
            Kind::Val if s.flags.has(t::OBJECT) => "object",
            Kind::Class if flags.is(f::TRAIT) || u.is_trait(sym) => "trait",
            Kind::Class => "class",
            Kind::Type | Kind::TypeParam => "type",
            Kind::Def => "method",
            Kind::Package => "package",
            _ if flags.is(f::MUTABLE) || s.flags.has(t::MUTABLE) => "variable",
            _ if flags.is(f::LAZY) || s.flags.has(t::LAZY) => "lazy value",
            _ => "value",
        };
        format!("{kind} {}", s.name)
    }

    /// A binder no other method or type lambda has, of file `SCRIPT_BINDERS`.
    pub fn fresh_binder(&mut self) -> Binder {
        self.binders += 1;
        Binder(SCRIPT_BINDERS, self.binders)
    }
}

/// The dotty flags pickled as one TASTy modifier each, of terms and types.
const COMMON_TAGS: [(FlagSet, u8); 20] = [
    (f::PRIVATE, t::PRIVATE),
    (f::PROTECTED, t::PROTECTED),
    (f::CASE, t::CASE),
    (f::OVERRIDE, t::OVERRIDE),
    (f::INLINE, t::INLINE),
    (f::MACRO, t::MACRO),
    (f::JAVA_STATIC, t::STATIC),
    (f::MODULE, t::OBJECT),
    (f::ENUM, t::ENUM),
    (f::LOCAL, t::LOCAL),
    (f::SYNTHETIC, t::SYNTHETIC),
    (f::ARTIFACT, t::ARTIFACT),
    (f::TRANSPARENT, t::TRANSPARENT),
    (f::INFIX, t::INFIX),
    (f::INVISIBLE, t::INVISIBLE),
    (f::ERASED, t::ERASED),
    (f::EXPORTED, t::EXPORTED),
    (f::GIVEN, t::GIVEN),
    (f::IMPLICIT, t::IMPLICIT),
    (f::TRACKED, t::TRACKED),
];
/// The dotty flags pickled as one TASTy modifier each, of terms only.
const TERM_TAGS: [(FlagSet, u8); 7] = [
    (f::MUTABLE, t::MUTABLE),
    (f::ACCESSOR, t::FIELDaccessor),
    (f::CASE_ACCESSOR, t::CASEaccessor),
    (f::HAS_DEFAULT, t::HASDEFAULT),
    (f::EXTENSION_METHOD, t::EXTENSION),
    (f::PARAM_ACCESSOR, t::PARAMsetter),
    (f::SUPER_PARAM_ALIAS, t::PARAMalias),
];
/// The dotty flags pickled as one TASTy modifier each, of types only.
const TYPE_TAGS: [(FlagSet, u8); 8] = [
    (f::SEALED, t::SEALED),
    (f::ABSTRACT, t::ABSTRACT),
    (f::TRAIT, t::TRAIT),
    (f::COVARIANT, t::COVARIANT),
    (f::CONTRAVARIANT, t::CONTRAVARIANT),
    (f::OPAQUE, t::OPAQUE),
    (f::OPEN, t::OPEN),
    (f::INTO, t::INTO),
];

/// The TASTy modifiers `TreePickler.pickleFlags` writes for dotty flags `flags`.
pub fn pickled(flags: FlagSet, is_term: bool) -> Flags {
    let flags = if is_term { flags.to_term_flags() } else { flags.to_type_flags() };
    let mut out = Flags::default();
    let kind_specific: &[(FlagSet, u8)] = if is_term { &TERM_TAGS } else { &TYPE_TAGS };
    for &(flag, tag) in COMMON_TAGS.iter().chain(kind_specific) {
        if flags.is(flag) {
            out = out.with(tag);
        }
    }
    let not_module = !flags.is(f::MODULE);
    if flags.is(f::FINAL) && not_module {
        out = out.with(t::FINAL);
    }
    if is_term {
        if flags.is(f::LAZY) && not_module {
            out = out.with(t::LAZY);
        }
        if flags.is(f::ABS_OVERRIDE) {
            out = out.with(t::ABSTRACT).with(t::OVERRIDE);
        }
        if flags.is_all_of(f::METHOD.or(f::STABLE_REALIZABLE)) {
            out = out.with(t::STABLE);
        }
    }
    out
}

/// Determines the dotty flags of symbol `s` read from TASTy, as `pickled` writes them: its
/// modifiers, `METHOD` for a method and `DEFERRED` for an abstract member.
pub fn unpickled(u: &Universe, s: SymbolId) -> FlagSet {
    let sym = u.symbol(s);
    let is_term = sym.kind.is_term();
    let kind_specific: &[(FlagSet, u8)] = if is_term { &TERM_TAGS } else { &TYPE_TAGS };
    let mut out = FlagSet::default();
    for &(flag, tag) in COMMON_TAGS.iter().chain(kind_specific) {
        if sym.flags.has(tag) {
            out = out.or(flag);
        }
    }
    let marks = [(t::FINAL, f::FINAL), (t::LAZY, f::LAZY)];
    for (_, flag) in marks.into_iter().filter(|&(tag, _)| sym.flags.has(tag)) {
        out = out.or(flag);
    }
    if is_term && sym.flags.has(t::ABSTRACT) && sym.flags.has(t::OVERRIDE) {
        out = out.or(f::ABS_OVERRIDE);
    }
    if sym.kind == Kind::Def {
        out = out.or(f::METHOD);
    }
    if u.is_deferred(s) {
        out = out.or(f::DEFERRED);
    }
    out
}
