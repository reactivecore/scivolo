//! Typing contexts (dotty's `Context` as far as typing reads it): the owner, the mode, and a
//! chain of scopes and imports that `find_ref` walks outward.

use tasty::SymbolId;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LevelId(u32);

/// Typing modes (dotty's `Mode`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Mode(u32);

impl Mode {
    pub const NONE: Mode = Mode(0);
    pub const PATTERN: Mode = Mode(1);
    /// A path that is the qualifier of a selection or an import, where a package may stand.
    pub const QUALIFIER: Mode = Mode(2);
    /// A search for a reflexive `CanEqual` instance, as under `strictEquality`.
    pub const STRICT_EQUALITY: Mode = Mode(4);
    /// The type argument of `constValue` or `constValueOpt`, where a compile-time operation type
    /// may stand.
    pub const CONST_VALUE_ARG: Mode = Mode(8);
    /// The type tree of a typed pattern, whose wildcard arguments become pattern-bound types.
    pub const PATTERN_TYPE: Mode = Mode(16);
    /// The qualifier of an `apply` selection, itself and not the trees in it.
    pub const APPLY_QUALIFIER: Mode = Mode(32);
    /// The left-hand side of an assignment, where a context function value stays unapplied.
    pub const ASSIGNMENT_LHS: Mode = Mode(64);
    /// An implicit search whose argument is dropped, only its existence checked.
    pub const EXISTENCE: Mode = Mode(128);
    /// A case of an inline match, whose patterns the inliner matches at the call.
    pub const INLINE_CASE: Mode = Mode(256);
    /// The name of an extractor, which refers to no method (dotty's `UnapplySelectionProto`).
    pub const EXTRACTOR: Mode = Mode(512);
    /// The name of an extension method applied to its receiver, which refers to extension methods
    /// only (dotty's `findRef` with `ExtensionMethod` required).
    pub const EXTENSION_METHOD: Mode = Mode(1024);
    /// The body of a term quote pattern `'{ ... }`, outside its splices.
    pub const QUOTED_EXPR_PATTERN: Mode = Mode(2048);
    /// The body of a type quote pattern `'[ ... ]`.
    pub const QUOTED_TYPE_PATTERN: Mode = Mode(4096);
    /// Either quote pattern body (dotty's `QuotedPatternBits`).
    pub const QUOTED_PATTERN: Mode = Mode(2048 | 4096);
    /// The capture set of a `@retains` annotation.
    pub const IN_CAPTURE_SET: Mode = Mode(8192);
    /// An implicit search that synthesizes no outermost argument (dotty's `inferImplicit`, not
    /// `inferImplicitArg`).
    pub const NO_SYNTHESIS: Mode = Mode(16384);
    /// The parent types of a class or the written type of a definition being completed, whose
    /// classes without type parameters stay uncompleted.
    pub const PENDING_CLASSES: Mode = Mode(32768);
    /// The reference of a singleton type, where a context function value stays unapplied
    /// (dotty's `SingletonTypeProto`).
    pub const SINGLETON_REF: Mode = Mode(65536);
    /// The qualifier of `m.apply(args)`, itself and not the trees in it, where a method stays
    /// unexpanded (dotty's `ptWithoutRedundantApply`).
    pub const REDUNDANT_APPLY: Mode = Mode(131072);
    /// The class of a constructor proxy looked up by its name, where type aliases, which get no
    /// constructor proxies, are passed over (dotty's companion class of the proxy found).
    pub const PROXY_CLASS: Mode = Mode(262144);
    /// The lookup of a name applied to arguments, `C(...)` (dotty's `FunOrPolyProto`).
    pub const APPLIED_NAME: Mode = Mode(524288);
    /// The constructor call of an applied constructor type `C(x)`, which only gives its type and
    /// is gone before erasure checks its references.
    pub const CONSTRUCTOR_TYPE: Mode = Mode(1048576);
    /// The typing of an implicit candidate or of a macro's `Select.overloaded`, which converts
    /// nothing by an implicit (dotty's `ImplicitsEnabled` retracted).
    pub const NO_VIEWS: Mode = Mode(2097152);
    /// The adapting of an implicit candidate's application, whose misfit only rejects the candidate:
    /// recorded without the message of a type mismatch.
    pub const CANDIDATE: Mode = Mode(4194304);

    pub fn is(self, m: Mode) -> bool {
        self.0 & m.0 != 0
    }

    pub fn with(self, m: Mode) -> Mode {
        Mode(self.0 | m.0)
    }

    pub fn without(self, m: Mode) -> Mode {
        Mode(self.0 & !m.0)
    }

    /// The modes of `self` among `m`.
    pub fn within(self, m: Mode) -> Mode {
        Mode(self.0 & m.0)
    }
}

/// What a level of the context chain makes visible.
pub enum Level {
    /// The symbols entered in a block, a method's parameters or a pattern, by name.
    Scope(Vec<(String, SymbolId)>),
    /// The members of a class or package, `owner`.
    Members(SymbolId),
    /// An import (dotty's `ImportInfo`), by its index in the typer's imports.
    Import(usize),
}

struct Entry {
    outer: Option<LevelId>,
    level: Level,
    /// How many scope and members levels the chain has from this one outward.
    nesting: u32,
}

/// The levels of all contexts of a unit.
#[derive(Default)]
pub struct Levels {
    all: Vec<Entry>,
}

impl Levels {
    pub fn push(&mut self, outer: Option<LevelId>, level: Level) -> LevelId {
        let nesting = outer.map_or(0, |o| self.nesting(o)) + u32::from(!matches!(level, Level::Import(_)));
        self.all.push(Entry { outer, level, nesting });
        LevelId(self.all.len() as u32 - 1)
    }

    /// The nesting of the scope of `id` (dotty's `Context.nestingLevel`).
    pub fn nesting(&self, id: LevelId) -> u32 {
        self.all[id.0 as usize].nesting
    }

    pub fn get(&self, id: LevelId) -> &Level {
        &self.all[id.0 as usize].level
    }

    pub fn outer(&self, id: LevelId) -> Option<LevelId> {
        self.all[id.0 as usize].outer
    }

    /// The level whose definitions an import at `id` shares a scope with: `id` itself or the next
    /// scope or members level outward (dotty's `ctx.scope`).
    pub fn def_scope(&self, id: LevelId) -> Option<LevelId> {
        let mut l = Some(id);
        while let Some(i) = l {
            if !matches!(self.get(i), Level::Import(_)) {
                return Some(i);
            }
            l = self.outer(i);
        }
        None
    }

    /// The symbols entered in scope level `id`.
    pub fn scope_symbols(&self, id: LevelId) -> Vec<SymbolId> {
        match self.get(id) {
            Level::Scope(entries) => entries.iter().map(|&(_, s)| s).collect(),
            _ => Vec::new(),
        }
    }

    /// The symbol entered as `name` that `keep` accepts in the scope level `sym` is entered in.
    pub fn scope_mate(&self, sym: SymbolId, name: &str, keep: impl Fn(SymbolId) -> bool) -> Option<SymbolId> {
        let mut entries = self.scope_of(sym).iter();
        entries.find(|&&(ref n, s)| n == name && s != sym && keep(s)).map(|&(_, s)| s)
    }

    /// The symbols of the scope level `sym` is entered in, with the names they are entered as.
    pub fn scope_of(&self, sym: SymbolId) -> &[(String, SymbolId)] {
        let scope = self.all.iter().find_map(|e| match &e.level {
            Level::Scope(entries) if entries.iter().any(|&(_, s)| s == sym) => Some(&entries[..]),
            _ => None,
        });
        scope.unwrap_or_default()
    }

    /// Enters `sym` as `name` in scope level `id`.
    pub fn enter(&mut self, id: LevelId, name: &str, sym: SymbolId) {
        if let Level::Scope(entries) = &mut self.all[id.0 as usize].level {
            entries.push((name.to_owned(), sym));
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub owner: SymbolId,
    pub level: LevelId,
    pub mode: Mode,
    /// The staging level (dotty's `StagingLevel.level`): +1 in a quote, -1 in a splice.
    pub staging: i32,
    /// The most recent not-null info (`Nullables::with_not_null`).
    pub nulls: Option<u32>,
    /// Whether the context is one of dotty's inlining phase (`ctx.isAfterTyper`), as in the
    /// expansion of a call of a non-transparent inline method.
    pub after_typer: bool,
}

impl Ctx {
    /// The context of a unit: the top-level packages, then the wildcard imports of `java.lang`,
    /// `scala` and `Predef` (dotty's `rootImports`), outermost first; the empty package's
    /// members are the level of its package clause.
    pub fn root(t: &mut crate::Typer) -> Ctx {
        let root = t.u.root();
        let java_lang = t.u.intern_type(tasty::Type::Package(t.defn.java_lang));
        let scala = t.u.intern_type(tasty::Type::Package(t.defn.scala));
        let predef = crate::defn::type_ref(t.u, t.defn.predef);
        let level = t.levels.push(None, Level::Members(root));
        let level = t.root_import(Some(level), java_lang);
        let level = t.root_import(Some(level), scala);
        let level = t.root_import(Some(level), predef);
        Ctx { owner: root, level, mode: Mode::NONE, staging: 0, nulls: None, after_typer: false }
    }

    pub fn with_owner(self, owner: SymbolId) -> Ctx {
        Ctx { owner, ..self }
    }

    /// Determines the context of code expanded in an implicit candidate but typed after the search,
    /// as the expansion of an inline conversion: with views and with messages for its misfits.
    pub fn outside_candidate(self) -> Self {
        self.with_mode(self.mode.without(Mode::NO_VIEWS).without(Mode::CANDIDATE))
    }

    pub fn with_mode(self, mode: Mode) -> Ctx {
        Ctx { mode, ..self }
    }

    pub fn adding(self, mode: Mode) -> Ctx {
        Ctx { mode: self.mode.with(mode), ..self }
    }
}
