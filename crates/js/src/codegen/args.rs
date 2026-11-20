// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The arguments of calls (dotty's `genActualArgs`), but those of repeated parameters.

use super::{Gen, unsupported};
use lower::Result;
use names::nme;
use sjsir::Tree;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

/// The prefix of the methods of `ScalaRunTime` and `Predef` wrapping arrays as sequences.
const WRAP_PREFIX: &str = "wrap";
/// The suffix of those methods.
const WRAP_SUFFIX: &str = "Array";

impl Gen<'_, '_> {
    /// Generates the arguments `args` of a call `t` of method `m` (dotty's `genActualArgs`);
    /// refuses arguments of repeated parameters and wrapped arrays, which dotty makes calls of
    /// Scala.js's own varargs.
    pub fn gen_args(&mut self, m: SymbolId, args: &[TNodeId], t: TNodeId) -> Result<Vec<Tree>> {
        if self.has_repeated_param(m) || args.iter().any(|&a| self.wraps_array(a)) {
            return unsupported(self.l.tpd.span(t), "an argument of a repeated parameter on Scala.js");
        }
        args.iter().map(|&a| self.gen_expr(a)).collect()
    }

    /// Tells whether a parameter of method `m` is repeated in its type.
    fn has_repeated_param(&mut self, m: SymbolId) -> bool {
        let mut info = self.l.u.info(m);
        if let Some(p) = self.l.u.poly(info) {
            info = p.result;
        }
        while let Some(method) = self.l.u.method(info) {
            let (params, result) = (method.param_types(), method.result);
            if params.into_iter().any(|p| self.l.u.repeated_elem(p).is_some()) {
                return true;
            }
            info = result;
        }
        false
    }

    /// Tells whether `t`, but for casts, wraps an array as a sequence (dotty's `WrapArray`).
    fn wraps_array(&self, t: TNodeId) -> bool {
        let t = self.l.tpd.strip_typed(t);
        let fun = match *self.l.tpd.tree(t) {
            T::Apply { fun, .. } => fun,
            T::TypeApply { fun, .. } => {
                return matches!(*self.l.tpd.tree(fun), T::Select { qualifier, .. } if self.wraps_array(qualifier));
            }
            _ => return false,
        };
        let fun = self.l.tpd.meth_part(fun);
        self.l.tpd.sym(fun).is_some_and(|m| {
            let name = &self.l.u.symbol(m).name;
            name == nme::GENERIC_WRAP_ARRAY || name.starts_with(WRAP_PREFIX) && name.ends_with(WRAP_SUFFIX)
        })
    }
}
