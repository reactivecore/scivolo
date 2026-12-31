// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala

use crate::symbols::{Kind, SymbolId, Universe};
use names::tpnme;

/// The well-known symbols: the packages `scala` and `java.lang` and the classes without TASTy,
/// entered with the universe; `Predef`, `Unit` and `String`, entered by `enter_library_defn`;
/// and those each copy resolves on its first use. Those of the library are its TASTy's, else,
/// when the sources are the library, its sources' (ADR 0145).
#[derive(Clone, Copy)]
pub struct Defn {
    pub scala: SymbolId,
    pub java_lang: SymbolId,
    pub any: SymbolId,
    pub any_kind: SymbolId,
    pub matchable: SymbolId,
    pub nothing: SymbolId,
    pub null: SymbolId,
    pub singleton: SymbolId,
    pub any_ref: SymbolId,
    pub object: SymbolId,
    /// dotty's `<special-ops>.<FromJavaObject>`, the alias of `Object` that Java signatures have
    /// for it and that every type conforms to.
    pub from_java_object: SymbolId,
    /// `scala.AnyVal`, from the library's TASTy.
    pub any_val: Option<SymbolId>,
    /// The `Predef` object, its value; the root package until `enter_library_defn` has run.
    pub predef: SymbolId,
    /// The root package until `enter_library_defn` has run.
    pub unit: SymbolId,
    /// The root package until `enter_library_defn` has run.
    pub string: SymbolId,
    pub on_first_use: OnFirstUse,
}

/// The well-known symbols a copy of `Defn` resolves on first use.
#[derive(Clone, Copy)]
pub struct OnFirstUse {
    throwable: Option<SymbolId>,
    array: Option<SymbolId>,
    main_annot: Option<SymbolId>,
    command_line_parser: Option<SymbolId>,
    comparable: Option<SymbolId>,
    java_serializable: Option<SymbolId>,
    pair_module: Option<SymbolId>,
    boolean: Option<SymbolId>,
}

impl Defn {
    /// The placeholder until the universe has entered its builtins.
    pub const PENDING: Defn = {
        let r = SymbolId(0);
        Defn {
            scala: r,
            java_lang: r,
            any: r,
            any_kind: r,
            matchable: r,
            nothing: r,
            null: r,
            singleton: r,
            any_ref: r,
            object: r,
            from_java_object: r,
            any_val: None,
            predef: r,
            unit: r,
            string: r,
            on_first_use: OnFirstUse {
                throwable: None,
                array: None,
                main_annot: None,
                command_line_parser: None,
                comparable: None,
                java_serializable: None,
                pair_module: None,
                boolean: None,
            },
        }
    };

    /// Determines whether `s` is a well-known symbol, of those resolved on first use only the
    /// resolved ones.
    pub fn is_well_known(&self, s: SymbolId) -> bool {
        let first_use = self.on_first_use;
        let known = [self.scala, self.java_lang, self.any, self.any_kind, self.matchable, self.nothing];
        let more = [self.null, self.singleton, self.any_ref, self.object, self.from_java_object];
        let library = [self.predef, self.unit, self.string];
        let resolved = [
            first_use.throwable,
            first_use.array,
            first_use.main_annot,
            first_use.command_line_parser,
            first_use.comparable,
            first_use.java_serializable,
            first_use.pair_module,
            first_use.boolean,
        ];
        known.into_iter().chain(more).chain(library).any(|k| k == s)
            || resolved.into_iter().chain([self.any_val]).any(|k| k == Some(s))
    }

    /// Replaces well-known symbol `old` by `new`, as a definition of the unit does when the
    /// library is the unit (dotty's `Definitions` looked up in the run that defines them).
    pub fn replace(&mut self, old: SymbolId, new: SymbolId) {
        let first_use = &mut self.on_first_use;
        let fields = [
            &mut self.scala,
            &mut self.java_lang,
            &mut self.any,
            &mut self.any_kind,
            &mut self.matchable,
            &mut self.nothing,
            &mut self.null,
            &mut self.singleton,
            &mut self.any_ref,
            &mut self.object,
            &mut self.from_java_object,
            &mut self.predef,
            &mut self.unit,
            &mut self.string,
        ];
        for s in fields.into_iter().filter(|s| **s == old) {
            *s = new;
        }
        let resolved = [
            &mut self.any_val,
            &mut first_use.throwable,
            &mut first_use.array,
            &mut first_use.main_annot,
            &mut first_use.command_line_parser,
            &mut first_use.comparable,
            &mut first_use.java_serializable,
            &mut first_use.pair_module,
            &mut first_use.boolean,
        ];
        for s in resolved.into_iter().filter(|s| **s == Some(old)) {
            *s = Some(new);
        }
    }

    pub fn throwable(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        resolved(&mut self.on_first_use.throwable, u, self.java_lang, tpnme::THROWABLE, Kind::Class)
    }

    pub fn array(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        resolved(&mut self.on_first_use.array, u, self.scala, tpnme::ARRAY, Kind::Class)
    }

    pub fn main_annot(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        resolved(&mut self.on_first_use.main_annot, u, self.scala, "main", Kind::Class)
    }

    /// The `scala.util.CommandLineParser` object, its value.
    pub fn command_line_parser(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        let slot = &mut self.on_first_use.command_line_parser;
        if let Some(s) = *slot {
            return Ok(s);
        }
        let util = u.package("scala.util").ok_or("package scala.util missing from the library")?;
        resolved(slot, u, util, "CommandLineParser", Kind::Val)
    }

    /// The `java.lang.Comparable` trait.
    pub fn comparable(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        resolved(&mut self.on_first_use.comparable, u, self.java_lang, tpnme::COMPARABLE, Kind::Class)
    }

    /// The `java.io.Serializable` trait.
    pub fn java_serializable(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        let slot = &mut self.on_first_use.java_serializable;
        if let Some(s) = *slot {
            return Ok(s);
        }
        let io = u.package("java.io").ok_or("package java.io missing from the library")?;
        resolved(slot, u, io, tpnme::SERIALIZABLE, Kind::Class)
    }

    /// The `*:` object of non-empty tuples, its value.
    pub fn pair_module(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        resolved(&mut self.on_first_use.pair_module, u, self.scala, "*:", Kind::Val)
    }

    /// The `scala.Boolean` class.
    pub fn boolean(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        resolved(&mut self.on_first_use.boolean, u, self.scala, tpnme::BOOLEAN, Kind::Class)
    }
}

impl Universe {
    /// The well-known symbols, those resolved on first use not yet resolved.
    pub fn defn(&self) -> Defn {
        self.defn
    }

    /// Enters `Predef`, `Unit` and `String` into the well-known symbols, looked up anew, and
    /// `AnyVal` if not yet there; returns them. When the sources are the library, those it lacks
    /// are stand-ins for the sources' definitions.
    pub fn enter_library_defn(&mut self) -> Result<Defn, String> {
        let d = self.defn;
        let predef = self.well_known_member(d.scala, tpnme::PREDEF, Kind::Val)?;
        let unit = self.well_known_member(d.scala, tpnme::UNIT, Kind::Class)?;
        let any_val = match d.any_val {
            None if self.compiles_scala_library() => {
                Some(self.well_known_member(d.scala, tpnme::ANY_VAL, Kind::Class)?)
            }
            found => found,
        };
        let object = self.library_member(d.java_lang, tpnme::OBJECT, Kind::Class)?;
        debug_assert_eq!(object, d.object);
        let string = self.library_member(d.java_lang, tpnme::STRING, Kind::Class)?;
        self.defn = Defn { predef, unit, string, any_val, ..d };
        Ok(self.defn)
    }

    /// Replaces well-known symbol `old` by `new` in the universe's well-known symbols.
    pub fn replace_defn(&mut self, old: SymbolId, new: SymbolId) {
        self.defn.replace(old, new);
    }

    /// The first declaration `name` of `kind` of `owner`, else why there is none.
    pub fn library_member(&mut self, owner: SymbolId, name: &str, kind: Kind) -> Result<SymbolId, String> {
        let found = self.decl(owner, name).map_err(|e| e.to_string())?;
        found
            .into_iter()
            .find(|&s| self.symbol(s).kind == kind)
            .ok_or_else(|| format!("{}.{name} missing from the library", self.full_name(owner)))
    }
}

/// `slot`, else the member `name` of `kind` of `owner`, kept in `slot`.
fn resolved(
    slot: &mut Option<SymbolId>,
    u: &mut Universe,
    owner: SymbolId,
    name: &str,
    kind: Kind,
) -> Result<SymbolId, String> {
    if let Some(s) = *slot {
        return Ok(s);
    }
    let s = u.library_member(owner, name, kind)?;
    *slot = Some(s);
    Ok(s)
}
