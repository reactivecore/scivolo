// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//! The `ContextResultCount` annotation `PostTyper` gives a method whose right-hand side is a
//! context closure (dotty's `annotateContextResults`), and the names of context closures'
//! parameters.

use super::names::local_name;
use super::{Refusal, TreePickler};
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T, context_result_count};
use names::{name_kinds, nme};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::defn::CONTEXT_RESULT_COUNT;
use tasty::tags::{ANNOTATION, APPLY, INTconst, NEW, SELECTin};
use tasty::write::Name;

impl TreePickler<'_> {
    /// Determines the name of local definition `s`: of a context closure parameter named after its
    /// expected type's parameter `p` the unique name `p` with separator `contextual$` (dotty's
    /// `ContextFunctionParamName`), else `local_name`'s.
    pub fn def_name(&self, s: SymbolId) -> Name {
        match self.tpd.context_param(s) {
            Some(num) => {
                let under = Box::new(Name::utf8(&self.u.symbol(s).name));
                Name::Unique { under, sep: name_kinds::CONTEXT_FUNCTION_PARAM.to_owned(), num }
            }
            None => local_name(self.u, self.names, s),
        }
    }

    /// Writes `@ContextResultCount(n)` for method `sym` of definition `method` if its right-hand
    /// side nests `n > 0` context closures, but for an anonymous function (dotty's
    /// `annotateContextResults`); its positions come before those of the method's children.
    pub fn context_result_annotation(&mut self, sym: SymbolId, method: TNodeId) -> Result<(), Refusal> {
        let T::DefDef { tpt, rhs: Some(rhs), .. } = *self.tpd.tree(method) else { return Ok(()) };
        let count = context_result_count(self.tpd, self.u, tpt, rhs);
        if count == 0 || self.u.symbol(sym).name == nme::ANON_FUN {
            return Ok(());
        }
        let class = self.u.class_ref(CONTEXT_RESULT_COUNT);
        let class = self.u.class_symbol(class).ok_or("a library without ContextResultCount")?;
        let init = self.u.decls_named(class, nme::CONSTRUCTOR).first().copied();
        let init = init.ok_or("an annotation class without a constructor")?;
        let class = type_ref(self.u, class);
        let at = Span::at(self.tpd.span(method).point());
        self.with_length(ANNOTATION, &mut |p| {
            p.ty(class, false)?;
            p.with_length(APPLY, &mut |p| {
                p.with_length(SELECTin, &mut |p| {
                    p.signed_name(init, true)?;
                    p.byte(NEW);
                    p.synthetic_here(at, Some(method));
                    p.ty(class, false)?;
                    p.ty(class, false)
                })?;
                p.synthetic_here(at, Some(method));
                p.byte(INTconst);
                p.buf.buf.write_long_int(count as i64);
                Ok(())
            })
        })
    }
}
