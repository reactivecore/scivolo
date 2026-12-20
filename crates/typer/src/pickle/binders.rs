//! The addresses of the type lambdas, method types and recursive types being pickled, by binder,
//! and the sharing keys that hold them.

use super::{Refusal, TreePickler};
use tasty::Binder;
use tasty::write::Addr;

impl TreePickler<'_> {
    /// Pickles `pickle`, the type `binder` at `at`, whose references to the binder name `at`; those
    /// after it in an enclosing type of the same binder, as a type lambda with one of itself
    /// substituted, name the enclosing type's address again.
    pub fn within_binder(
        &mut self,
        binder: Binder,
        at: Addr,
        pickle: &mut dyn FnMut(&mut Self) -> Result<(), Refusal>,
    ) -> Result<(), Refusal> {
        self.drop_keys_of(binder);
        let outer = self.binders.insert(binder, at);
        self.inside.push(binder);
        let pickled = pickle(self);
        self.inside.pop();
        if let Some(outer) = outer {
            self.binders.insert(binder, outer);
        }
        self.drop_keys_of(binder);
        pickled
    }

    /// Drops the keys of the types that refer to `binder` outside their own type: they hold its
    /// address, or its parameters' definitions.
    fn drop_keys_of(&mut self, binder: Binder) {
        if !self.keying {
            for t in self.binder_keyed.remove(&binder).unwrap_or_default() {
                self.keys.remove(&t);
            }
        }
    }

    /// Notes that the type keyed, if any, refers to `binder`.
    pub fn note_binder(&mut self, binder: Binder) {
        if self.keying && !self.inside.contains(&binder) && !self.key_binders.contains(&binder) {
            self.key_binders.push(binder);
        }
    }
}
