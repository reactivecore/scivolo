// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala

use super::{Refusal, Unpickler};
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{Span, TName};
use tasty::{NodeId, Type};

impl Unpickler<'_> {
    /// `SUPER this mixin?` at `id`, typed `Super(this, owner)` with the mixin's class as owner if
    /// given, else the parents of the class intersected (dotty's `TypeAssigner.superType`).
    pub fn super_(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let this = self.term(k[0])?;
        let cls = self.tpd.sym(this).ok_or("super of an unknown class read from TASTy")?;
        let this_tpe = self.tpd.tpe(this);

        let (mix, owner) = match k.get(1) {
            Some(&m) => {
                let mixin = self.ty(m);
                let mixin = self.u.class_symbol(mixin).ok_or("super of an unknown mixin read from TASTy")?;
                let name = self.tname(m, true);
                let mix = self.bare(T::Ident { name }, None, None);
                (self.positioned(m, mix), type_ref(self.u, mixin))
            }
            None => {
                let name = TName { name: self.names.intern(""), is_type: true };
                let mut parents = self.u.parents(cls).into_iter();
                let first = parents.next().unwrap_or(tasty::ANY);
                let owner = parents.fold(first, |acc, p| self.u.intern_type(Type::And(acc, p)));
                (self.tpd.node(T::Ident { name }, Span::NONE, None, None), owner)
            }
        };

        let tpe = self.u.intern_type(Type::Super(this_tpe, owner));
        Ok(self.bare(T::Super { qual: this, mix }, Some(tpe), Some(cls)))
    }
}
