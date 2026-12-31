// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//! The aliases `ImpureFunctionN` and `ImpureContextFunctionN` that dotty's `Definitions` gives the
//! `scala` package: `FunctionN` and `ContextFunctionN` of the same parameters, contravariant in
//! the parameter types and covariant in the result.

use super::builtin::synthetic;
use super::{Kind, SymbolId, Universe};
use crate::types::Type;
use crate::{ANY, NOTHING};
use names::tpnme;

/// The largest arity of a function class.
const MAX_ARITY: usize = 22;

/// Enters the aliases into package `scala`.
pub fn enter(u: &mut Universe, scala: SymbolId) {
    let package = u.types.intern(Type::Package(scala));
    let bounds = u.types.intern(Type::Bounds(NOTHING, ANY));
    for base in [tpnme::FUNCTION, tpnme::CONTEXT_FUNCTION] {
        for n in 0..=MAX_ARITY {
            let class = u.types.intern_name(&format!("{base}{n}"));
            let class = u.types.intern(Type::TypeRef(package, class));
            let binder = u.fresh_binder();
            let mut params: Vec<_> =
                (0..n).map(|i| (u.types.intern_name(&format!("X{i}")), bounds)).collect();
            params.push((u.types.intern_name("R"), bounds));
            let args: Vec<_> = (0..=n).map(|i| u.types.intern(Type::Param(binder, i as u32))).collect();
            let result = u.types.intern_applied(class, &args);
            let info = u.types.intern_lambda(binder, &params, result);
            let mut variances = vec![-1; n];
            variances.push(1);
            u.declare_lambda_variances(binder, variances);
            let alias = synthetic(u, scala, &format!("Impure{base}{n}"), Kind::Type, &[]);
            u.infos.insert(alias, info);
        }
    }
}
