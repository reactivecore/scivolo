// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeEval.scala
//! The `scala.compiletime.ops.string` operations on constants (the `string` part of dotty's
//! `tryCompiletimeConstantFold`).

use super::super::Cmp;
use crate::tags::{CHARconst, INTconst};
use crate::types::{Type, TypeId};
use names::nme;

/// The object of `scala.compiletime.ops` with the operations on strings.
pub const STRING_OPS: &str = "string";

impl Cmp<'_> {
    /// Folds operation `name` of `scala.compiletime.ops.string` applied to the normalized `args`:
    /// `+`, `Length`, `CharAt` and `Substring` of constants, as `Length["ab"]` to `2`; `None` for
    /// an index out of range, where dotty reports an error. `Matches` of constants, which needs
    /// Java's regular expressions, refuses the reduction.
    pub fn fold_string(&mut self, name: &str, args: &[TypeId]) -> Option<TypeId> {
        let folded = match (name, args) {
            (nme::ADD, &[a, b]) => {
                let joined = [self.u.str_constant(a)?, self.u.str_constant(b)?].concat();
                return Some(self.u.utf16_str_type(&joined));
            }
            ("Length", &[s]) => Type::Constant(INTconst, self.u.str_constant(s)?.len() as i64),
            ("CharAt", &[s, i]) => {
                let (s, i) = (self.u.str_constant(s)?, self.int_constant(i)?);
                Type::Constant(CHARconst, i64::from(*s.get(usize::try_from(i).ok()?)?))
            }
            ("Substring", &[s, b, e]) => {
                let (s, b, e) = (self.u.str_constant(s)?, self.int_constant(b)?, self.int_constant(e)?);
                let (b, e) = (usize::try_from(b).ok()?, usize::try_from(e).ok()?);
                return Some(self.u.utf16_str_type(s.get(b..e)?));
            }
            ("Matches", &[s, r]) => {
                if self.u.str_constant(s).is_some() && self.u.str_constant(r).is_some() {
                    self.u.budgets.reductions_exhausted = true;
                }
                return None;
            }
            _ => return None,
        };
        Some(self.u.intern_type(folded))
    }
}
