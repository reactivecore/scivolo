//! Types printed whole, dealiased and in one form for sources and TASTy, for sbt's API hashes.

use super::{MAX_DEPTH, Printer};
use tasty::{Binder, NameId, Type, TypeId, Universe};

/// The deepest type nesting printed whole, beyond any type a program writes or infers.
const MAX_WHOLE_DEPTH: u32 = 512;

/// Prints type `t` as `tpe` does, but also its parts nested deeper than `tpe` shows, dealiased
/// but for annotated types (dotty's `dealiasKeepAnnots`), and the variances a type lambda
/// declares.
pub fn whole(u: &mut Universe, t: TypeId) -> String {
    Printer { u, binders: Vec::new(), whole: true }.tpe(t, 0)
}

impl Printer<'_> {
    /// The deepest type nesting this printer prints.
    pub fn max_depth(&self) -> u32 {
        if self.whole { MAX_WHOLE_DEPTH } else { MAX_DEPTH }
    }

    /// Dealiases `t` if this printer prints types whole and `t` is not annotated; a match alias
    /// such as `Tuple.Union[T]` stays.
    pub fn dealiased(&mut self, t: TypeId) -> TypeId {
        match *self.u.ty(t) {
            Type::Annotated(..) => t,
            _ if self.whole => self.u.dealias_keep_match(t),
            _ => t,
        }
    }

    /// Prints a type lambda with its declared variances, a lambda over bounds as the bounds
    /// over lambdas sources give, a lower bound `Nothing` without its lambda.
    pub fn whole_lambda(
        &mut self,
        binder: Binder,
        ps: &[(NameId, TypeId)],
        result: TypeId,
        n: u32,
    ) -> String {
        let declared = self.u.declared_variances(binder).filter(|v| v.iter().any(|&v| v != 0));
        let variances = declared.map_or_else(String::new, |v| format!("{v:?}"));
        let Type::Bounds(lo, hi) = *self.u.ty(result) else {
            let (ps, result) = self.bound(binder, ps, result, false, n);
            return format!("[{ps}] {variances}=>> {result}");
        };
        let (shown, hi) = self.bound(binder, ps, hi, false, n);
        let lo_sym = match *self.u.ty(lo) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(..) => self.u.resolve_ref(lo),
            _ => None,
        };
        let lo = match lo_sym == Some(self.u.defn().nothing) {
            true => self.tpe(lo, n),
            false => format!("[{shown}] {variances}=>> {}", self.bound(binder, ps, lo, false, n).1),
        };
        format!(">: {lo} <: [{shown}] {variances}=>> {hi}")
    }

    /// Whether `t` is a type lambda over bounds, which `whole_lambda` prints as bounds.
    pub fn is_lambda_over_bounds(&self, t: TypeId) -> bool {
        self.u.lambda(t).is_some_and(|l| self.u.bounds(l.result).is_some())
    }

    /// Prints repeated parameter type `t`, `<repeated>[T]` as sources give it or `Seq[T] @Repeated`
    /// as TASTy does, as `T*`.
    pub fn whole_repeated(&mut self, t: TypeId, n: u32) -> String {
        let elem = self.u.repeated_elem(t).expect("a repeated parameter type");
        format!("{}*", self.tpe(elem, n))
    }
}
