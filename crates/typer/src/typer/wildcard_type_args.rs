// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala

use super::Typer;
use crate::tpd::TNodeId;
use syntax::ast::NodeId;
use tasty::TypeId;

impl Typer<'_> {
    /// Reports the arguments `args` of types `types` of type application `id` of `tycon` that
    /// `check_args_not_cyclic` reports, or else each wildcard if `tycon` is a type definition
    /// other than a class or opaque type that `id` is in: `S[?]` in `type S[X] = Set[S[?]]` (dotty's
    /// `checkNoWildcard` of a `Provisional` type constructor). Returns whether there is one.
    pub fn check_type_args(
        &mut self,
        id: NodeId,
        tycon: TypeId,
        (args, types): (&[TNodeId], &[TypeId]),
    ) -> bool {
        if self.check_args_not_cyclic(id, types) {
            return true;
        }
        let completing = self.u.sym_of(tycon).and_then(|s| match self.syms.completions.get(&s) {
            Some(&crate::symbols::Completion::Completing(tree))
                if !self.u.is_class(s) && !self.u.symbol(s).is_opaque() =>
            {
                Some(tree)
            }
            _ => None,
        });
        if !completing.is_some_and(|tree| self.ast.span(tree).contains(self.ast.span(id))) {
            return false;
        }
        let mut found = false;
        for (&a, &t) in args.iter().zip(types) {
            if self.u.bounds(t).is_some() {
                self.error_at(self.tpd.span(a), "no wildcard type allowed here");
                found = true;
            }
        }
        found
    }
}
