// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala

use super::Typer;
use crate::tpd::TNodeId;
use syntax::ast::flags as f;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports each parent tree of class `cls` whose type names a constructor parameter of `cls`,
    /// as `class Foo1(val x: Int) extends Foo[x.type]`, its refinements left out (the parent check
    /// of dotty's `PostTyper.transform` of a class).
    pub fn check_parent_param_refs(&mut self, cls: SymbolId, parents: &[TNodeId]) {
        let ctor = self.syms.primary_ctors.get(&cls).copied();
        for &p in parents {
            let Some(tpe) = self.tpd.get(p).tpe else { continue };
            let parent = self.u.dealias(tpe);
            let parent = strip_refinements(self, parent);
            let mut names: Vec<String> = Vec::new();
            for part in self.type_parts(parent) {
                let Some(s) = self.u.sym_of(part) else { continue };
                let owner = self.u.symbol(s).owner;
                let accessor =
                    owner == Some(cls) && self.syms.flags.get(&s).is_some_and(|fl| fl.is(f::PARAM_ACCESSOR));
                let name = &self.u.symbol(s).name;
                if (accessor || (ctor.is_some() && owner == ctor)) && !names.contains(name) {
                    names.push(name.clone());
                }
            }
            if !names.is_empty() {
                let shown = self.u.show_user(tpe);
                let msg = format!(
                    "The type of a class parent cannot refer to constructor parameters, but {shown} refers to {}",
                    names.join(",")
                );
                self.error_at(self.tpd.span(p), msg);
            }
        }
    }
}

/// Type `t` without its refinements.
fn strip_refinements(t: &mut Typer<'_>, mut tpe: TypeId) -> TypeId {
    while let Type::Refined(parent, ..) = *t.u.ty(tpe) {
        tpe = parent;
    }
    tpe
}
