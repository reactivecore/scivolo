// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/CodeGen.scala
//   compiler/src/dotty/tools/backend/jvm/BCodeHelpers.scala
//   compiler/src/dotty/tools/backend/jvm/BCodeSkelBuilder.scala
//! A class file's bytes with the `Scala` marker, the `Scala3InlineInfo` attribute and the
//! `TASTY` attribute, the UUID of the class's TASTy (dotty's `genTastyAndSetAttributes`,
//! `pickleMarkerForeign`, `initJClass`).

use super::Gen;
use super::discovery::NonLocal;
use super::inline_info::{SCALA3_INLINE_INFO, empty_inline_info};
use classfile::{ClassFile, Lub};
use lower::{Lower, Unsupported};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::defn::SCALA_NATIVE_DIR;

impl Gen<'_, '_> {
    /// Refuses the unit whose classes are collected if its lowering made other super accessors than
    /// its TASTy declares, `pickled`, each its class and name. Those of a class only one of them
    /// defines are not compared: a trait in a quote is not lowered, a copy of a local class in an
    /// expansion not pickled, a class of a suspended file neither generated nor pickled.
    pub fn check_super_accessors(&self, pickled: &[(SymbolId, String)]) -> lower::Result<()> {
        let u = &self.l.u;
        let defined = |c: SymbolId| self.classes.values().any(|&d| d == Some(c));
        let made: Vec<(SymbolId, String)> = self
            .l
            .super_accessors()
            .filter_map(|a| Some((u.symbol(a).owner?, u.symbol(a).name.clone())))
            .filter(|a| !self.l.is_left_out(a.0))
            .filter(|a| u.records_super_accessors(a.0) && defined(a.0))
            .collect();
        if made.iter().any(|a| !pickled.contains(a)) {
            return Err(Unsupported::new(Span::NONE, "super accessors the TASTy lacks"));
        }
        if pickled.iter().any(|a| !made.contains(a) && defined(a.0)) {
            return Err(Unsupported::new(Span::NONE, "super accessors only the TASTy has"));
        }
        Ok(())
    }
}

/// Refuses class `cf`, defined at `at`, if it refers to a class of Scala Native's library that no
/// jar of the class path has.
pub fn check_native_references(l: &mut Lower, cf: &ClassFile, at: Span) -> lower::Result<()> {
    let references = cf.referenced_classes_where(|name| name.starts_with(SCALA_NATIVE_DIR));
    match references.into_iter().find(|name| !l.u.has_class_file(name)) {
        Some(name) => {
            let what =
                format!("Scala Native's `{}` without its jar on the class path", name.replace('/', "."));
            Err(Unsupported::new(at, what))
        }
        None => Ok(()),
    }
}

/// Adds the `Scala` marker to `cf`, then the `Scala3InlineInfo` attribute unless `cf` is a
/// mirror class.
pub fn scala_markers(cf: &mut ClassFile, mirror: bool) {
    cf.custom_attribute("Scala", Vec::new());
    if !mirror {
        cf.custom_attribute(SCALA3_INLINE_INFO, empty_inline_info());
    }
}

/// A class file: the class's internal name, its bytes (none for `tasty_only`), the TASTy its `TASTY` attribute names, the
/// index of its source file among the unit's files, and what Zinc knows of a class not local.
pub struct ClassBytes {
    pub name: String,
    pub bytes: Vec<u8>,
    pub tasty: Option<Vec<u8>>,
    pub source: usize,
    pub non_local: Option<NonLocal>,
}

impl ClassBytes {
    /// Class `cf` named `name` of the unit's file `source` with the `TASTY` attribute of `tasty`
    /// if given; `lub` gives the common superclass of two classes for its stack map frames.
    pub fn new(
        name: String,
        mut cf: ClassFile,
        (tasty, source): (Option<Vec<u8>>, usize),
        lub: &mut Lub,
    ) -> Result<Self, String> {
        if let Some(tasty) = &tasty {
            let header =
                tasty::Tasty::parse(tasty).map_err(|e| format!("our TASTy unreadable: {e:?}"))?.header;
            cf.custom_attribute("TASTY", header.uuid.to_vec());
        }
        Ok(ClassBytes { name, bytes: cf.bytes(lub)?, tasty, source, non_local: None })
    }
}
