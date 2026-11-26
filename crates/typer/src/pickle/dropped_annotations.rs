// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! The `@uncheckedVariance` annotations of inferred type arguments pickled without them, as
//! dotty's inference drops them (`instanceType`, `TypeOps.simplify`).

use super::annotation_origins::AnnotationOrigins;
use super::{Refusal, TreePickler};
use crate::tpd::Tree;
use crate::typer::variance_ops::is_unchecked_variance;
use tasty::{Type, TypeId};

impl TreePickler<'_> {
    /// Tells whether `annotated`, `parent` annotated with `annot`, is pickled as `parent` alone:
    /// an `@uncheckedVariance` of the inferred type argument pickled that its call's arguments and
    /// its expected type give as different trees (`AnnotationOrigins::gives_two_trees`), outside
    /// a super accessor's type and with a parent other than a skolem.
    pub fn dropped_by_inference(&mut self, annotated: TypeId, parent: TypeId, annot: TypeId) -> bool {
        let Some(tpt) = self.type_tree else { return false };
        if !matches!(self.tpd.tree(tpt), Tree::TypeTree { inferred: true })
            || self.annotation_seen.is_some()
            || matches!(self.u.ty(parent), Type::Skolem(..))
            || !is_unchecked_variance(self.u, annot)
        {
            return false;
        }
        let origins = self.origins.get_or_insert_with(|| AnnotationOrigins::new(self.u, self.tpd, self.root));
        origins.gives_two_trees(self.u, self.tpd, tpt, annotated)
    }

    /// Writes `parent` where the annotated type it stands for is pickled, without looking it up
    /// among the types pickled before: its key is the annotated type's, registered at this place.
    pub fn parent_in_place(&mut self, parent: TypeId) -> Result<(), Refusal> {
        let at = self.buf.buf.current_addr();
        self.new_type(parent, false, at)
    }
}
