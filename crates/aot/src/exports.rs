// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/linker/Reach.scala
//   tools/src/main/scala/scala/scalanative/codegen/llvm/AbstractCodeGen.scala
//! The functions `@exported` and `@exportAccessors` define, which C calls by their C names.

use crate::R;
use crate::classes::ClassId;
use crate::reach::Reach;
use nir::{Attr, Defn, DefnKind, GlobalId, Inst, Op, Pool, Val};

/// The C names of the exported functions of Scala Native's runtime that the C runtime of
/// `scivolo-aot` replaces: those of its exceptions, stack overflows, continuations and exhausted
/// heap.
const REPLACED: [&str; 7] = [
    "scalanative_Throwable_showStackTrace",
    "scalanative_Throwable_exceptionWrapper",
    "scalanative_Throwable_onCatchHandler",
    "scalanative_throwStackOverflowError",
    "scalanative_continuation_exception_to_failure",
    // Temporary until #1055 (OutOfMemoryError from an allocation): an exhausted heap ends the program.
    "scalanative_createOutOfMemoryError",
    "scalanative_throwOutOfMemoryErrorFallback",
];

/// Determines the C name function `defn` is defined under, as Scala Native's
/// `AbstractCodeGen.mangled`: that of an extern member, but not of an extern redirect (an
/// `@alwaysinline` one without `Attr::Extern`, which `unsafe.externRedirect` defines).
pub fn c_name(pool: &Pool, defn: &Defn) -> Option<String> {
    if !matches!(defn.kind, DefnKind::Define { .. }) {
        return None;
    }
    let name = nir::demangle::extern_name(pool.member_sig(defn.name)?)?;
    let inline = defn.attrs.iter().any(|a| matches!(a, Attr::AlwaysInline));
    let redirect = inline && !defn.attrs.iter().any(Attr::is_extern);
    (!redirect).then_some(name)
}

/// Names the owner of member `g` as Scala code does, e.g. `A.c` for `A$c$`.
pub fn owner_name(pool: &Pool, g: GlobalId) -> String {
    pool.top_name(g).trim_end_matches('$').replace('$', ".")
}

/// Names the method of its object that exported function `defn` calls, e.g. `A.one`; the object
/// alone if it calls none.
pub fn scala_name(pool: &Pool, defn: &Defn) -> String {
    let owner = owner_name(pool, defn.name);
    let DefnKind::Define { body, .. } = &defn.kind else { return owner };
    let called = body.insts.iter().find_map(|inst| match inst {
        Inst::Let { op: Op::Method { sig, .. }, .. } => nir::demangle::method_name(pool.str(*sig)),
        Inst::Let { op: Op::Call { ptr, .. }, .. } => match *pool.val(*ptr) {
            Val::Global(g, _) if pool.top_name(g) == pool.top_name(defn.name) => {
                nir::demangle::method_name(pool.member_sig(g)?)
            }
            _ => None,
        },
        _ => None,
    });
    match called {
        Some(method) => format!("{owner}.{method}"),
        None => owner,
    }
}

impl Reach<'_> {
    /// Reaches the exported functions of the classes, modules and traits linked from `first` on,
    /// as Scala Native's `Reach.reachExported` does for each one it reaches: the functions
    /// `@exported` and `@exportAccessors` define in an object. Not the runtime's hooks the codegen
    /// reaches itself (`codegen::reaches_hook`), nor those in `REPLACED`.
    pub fn reach_exported(&mut self, first: ClassId) -> R<()> {
        for cls in first..self.classes.all.len() as ClassId {
            let top = self.classes.get(cls).name;
            for g in self.world.extern_members(top).map_err(|e| e.to_string())? {
                let defn = self.world.defn(g).map_err(|e| e.to_string())?;
                let Some(name) = c_name(&self.world.pool, &defn) else { continue };
                if !crate::codegen::reaches_hook(&name) && !REPLACED.contains(&name.as_str()) {
                    self.func(g)?;
                }
            }
        }
        Ok(())
    }
}
