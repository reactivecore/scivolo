// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The `ScalaRunTime.wrapXArray(xs)` an inline argument `xs*` of an array binds (dotty's
//! `wrapArray` in `paramBindingDef`).

use super::{Inlining, Reflect, Unsupported};
use crate::tpd::TNodeId;
use names::nme;
use tasty::TypeId;
use tasty::defn::{ARRAY, OBJECT};

/// The classes without instances of their own at run time, wrapped generically.
const NOT_RUNTIME: [&str; 6] =
    ["scala.Any", "scala.AnyVal", "scala.Matchable", "scala.Nothing", "scala.Null", "scala.Singleton"];

/// The primitive classes, each wrapped by its own `wrapXArray`.
const PRIMITIVES: [&str; 9] = ["Boolean", "Byte", "Char", "Short", "Int", "Long", "Float", "Double", "Unit"];

impl Inlining<'_> {
    /// Determines the argument a proxy binds for inline argument `arg`, `seq*` of type
    /// `<repeated>[T]`, and its type: of an array `seq`, `seq` wrapped in the `ScalaRunTime`
    /// method dotty's `wrapArrayMethodName` picks for `T`; else `arg` of type `Seq[T]` `as_seq`.
    pub fn spread_binding(&mut self, arg: TNodeId, as_seq: TypeId) -> Result<(TNodeId, TypeId), Unsupported> {
        match self.wrapped_spread(arg)? {
            Some(wrapped) => Ok((wrapped, self.tpd.tpe(wrapped))),
            None => Ok((arg, as_seq)),
        }
    }

    /// The array `seq` of inline argument `arg`, `seq*`, wrapped as `spread_binding` does; `None`
    /// for a `seq` that is no array.
    fn wrapped_spread(&mut self, arg: TNodeId) -> Result<Option<TNodeId>, Unsupported> {
        let crate::tpd::Tree::Typed { expr: seq, .. } = *self.tpd.tree(arg) else { return Ok(None) };
        let (span, repeated) = (self.tpd.span(arg), self.tpd.tpe(arg));
        let array = self.u.class_ref(ARRAY);
        let array = self.u.class_symbol(array);
        let seq_tpe = self.u.widen(self.tpd.tpe(seq));
        if self.u.class_symbol(seq_tpe) != array {
            return Ok(None);
        }
        let Some(&[elem]) = self.u.applied(repeated).map(|(_, a)| a) else { return Ok(None) };
        let (generic, name) = self.wrapper(elem);
        let missing = (span, "ScalaRunTime's array wrappers");
        let runtime = self.u.package("scala.runtime").ok_or(missing)?;
        let module = self.u.decls_named(runtime, "ScalaRunTime").into_iter().find(|&d| self.u.is_module(d));
        let module = module.ok_or(missing)?;
        let class = self.u.module_class(module).ok_or(missing)?;
        let &wrap = self.u.decls_named(class, &name).first().ok_or(missing)?;
        let mut r = Reflect { u: &mut *self.u, tpd: &mut *self.tpd, names: &mut *self.names, span };
        let wrapped = (|| {
            let qual = r.local_ident(module)?;
            let fun = r.select(qual, wrap)?;
            let fun = if generic { r.applied_to_types(fun, &[elem])? } else { fun };
            r.apply(fun, &[seq])
        })();
        wrapped.map(Some).map_err(|what| (span, what).into())
    }

    /// Whether the wrapper of an array of `elem` takes a type argument, and its name (dotty's
    /// `wrapArrayMethodName`).
    fn wrapper(&mut self, elem: TypeId) -> (bool, String) {
        let Some(class) = self.u.class_symbol(elem) else { return (true, nme::GENERIC_WRAP_ARRAY.into()) };
        let name = self.u.full_name(class);
        if let Some(p) = name.strip_prefix("scala.").filter(|p| PRIMITIVES.contains(p)) {
            return (false, format!("wrap{p}Array"));
        }
        let object = self.u.class_ref(OBJECT);
        let object = self.u.class_symbol(object).expect("class Object");
        let reference = self.u.derives_from(class, object) && !NOT_RUNTIME.contains(&name.as_str());
        (true, if reference { nme::WRAP_REF_ARRAY } else { nme::GENERIC_WRAP_ARRAY }.into())
    }
}
