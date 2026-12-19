// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//! What a class definition says of its class: parents, optimizer hints, original name.

use super::{Gen, ir};
use lower::Result;
use sjsir::{ClassIdent, ClassName, OptimizerHints, OriginalName, Position};
use tasty::{Erased, Kind, SymbolId};

/// The annotation asking the optimizer to inline.
pub const INLINE_ANNOTATION: &str = "scala.inline";
/// The annotation asking the optimizer not to inline.
pub const NOINLINE_ANNOTATION: &str = "scala.noinline";
/// The prefix of the tuple classes the optimizer inlines.
const TUPLE_PREFIX: &str = "scala.Tuple";

impl Gen<'_, '_> {
    /// Determines the erased superclass of class `c`: its first parent that is no trait, `Object`
    /// for `AnyVal` or none.
    pub fn superclass(&mut self, c: SymbolId) -> SymbolId {
        let parents = self.l.u.parents(c);
        let classes = parents.into_iter().filter_map(|p| self.l.u.class_symbol(p));
        let classes: Vec<SymbolId> = classes.collect();
        let defn = self.l.u.defn();
        match classes.into_iter().find(|&p| !self.l.u.is_trait(p)) {
            Some(p) if Some(p) != defn.any_val => p,
            _ => defn.object,
        }
    }

    /// Determines the traits class `c` inherits but through its superclass, in declaration order
    /// (dotty's `directlyInheritedTraits`), each erased: `FunctionXXL` for a function trait of more
    /// parameters; those erased to `Object` are dropped, as erasure drops them from the parents.
    pub fn interfaces(&mut self, c: SymbolId, pos: &Position) -> Result<Vec<ClassIdent>> {
        let superclass = self.superclass(c);
        let any_val = self.l.u.defn().any_val;
        let bases = self.l.u.linearization(c);
        let inherited = bases.into_iter().skip(1).take_while(|&b| b != superclass && Some(b) != any_val);
        let mut traits: Vec<SymbolId> = inherited.collect();
        traits.reverse();
        let mut out = Vec::new();
        for t in traits {
            let name = self.l.u.full_name(t);
            let erased = self.l.u.class_ref(&name);
            out.push(match self.l.u.erase(erased) {
                Erased::Class(e) if e == tasty::defn::OBJECT => continue,
                Erased::Class(e) if e != name => {
                    ClassIdent { name: ir(ClassName::new(e))?, pos: pos.clone() }
                }
                _ => self.class_ident(t, pos)?,
            });
        }
        Ok(out)
    }

    /// Determines the optimizer hints of class `c`: inline if annotated so, a tuple class or a
    /// thunk of dynamic imports, noinline if annotated so.
    pub fn class_hints(&mut self, c: SymbolId) -> OptimizerHints {
        let full = self.l.u.full_name(c);
        let tuple = full.starts_with(TUPLE_PREFIX) && !full.ends_with('$');
        let mut hints = OptimizerHints::default();
        if tuple || self.l.u.is_annotated(c, INLINE_ANNOTATION) || self.is_dynamic_import_thunk(c) {
            hints = hints.with_inline();
        }
        if self.l.u.is_annotated(c, NOINLINE_ANNOTATION) {
            hints = hints.with_noinline();
        }
        hints
    }

    /// Determines the source name of class `c` if its IR name differs (dotty's
    /// `originalNameOfClass`).
    pub fn original_class_name(&mut self, c: SymbolId) -> OriginalName {
        let full = self.l.u.full_name(c);
        let encoded = full.split('.').all(|s| tasty::encode(s) == s);
        (!encoded).then(|| full.into())
    }

    /// Tells whether static forwarders go to class or trait `c`: a top-level one, or under
    /// `-scalajs-genStaticForwardersForNonTopLevelObjects` one nested in static objects only
    /// (dotty's `isCandidateForForwarders`).
    pub fn is_forwarder_candidate(&mut self, c: SymbolId) -> bool {
        let Some(owner) = self.l.original_owner(c) else { return false };
        let nested = self.settings.forwarders_for_nested_objects;
        self.l.u.symbol(owner).kind == Kind::Package || nested && self.is_static_owner(owner)
    }

    /// Tells whether `o` is an object reached from a package through objects only, by the
    /// owners before `LambdaLift`.
    fn is_static_owner(&self, o: SymbolId) -> bool {
        let owner = self.l.original_owner(o);
        self.l.u.is_module_class(o)
            && owner.is_some_and(|p| self.l.u.symbol(p).kind == Kind::Package || self.is_static_owner(p))
    }

    /// Determines the erased type of value `s` as erasure declares it: `BoxedUnit` for a
    /// value of type `Unit` or of a value class over it.
    pub fn symbol_erasure(&mut self, s: SymbolId) -> Erased {
        let info = self.l.u.info(s);
        let erased = self.l.u.erase_value(info);
        if !matches!(self.l.u.symbol(s).kind, Kind::Val | Kind::Param) {
            return erased;
        }
        match erased {
            Erased::Value(class, underlying) => Erased::Value(class, Box::new(underlying.boxing_unit())),
            e => e.boxing_unit(),
        }
    }
}
