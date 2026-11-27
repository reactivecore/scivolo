// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala

use super::Gen;
use super::refs::Qualifier;
use tasty::{SymbolId, Type as Ty};
use typer::tpd::TNodeId;

impl Gen<'_, '_> {
    /// Determines the prefix identifier `id` of a member stands for (dotty's
    /// `desugarIdentPrefix`): `this` of a class, or an object, the package object of a member
    /// selected through its package, the object a parameterless method of a class returns, as an
    /// export forwarder of an object does.
    pub fn ident_prefix(&mut self, id: TNodeId) -> Option<Qualifier> {
        let s = self.l.tpd.sym(id)?;
        if !self.l.u.symbol(s).owner.is_some_and(|o| self.l.u.is_class(o)) {
            return None;
        }
        let p = match *self.l.u.ty(self.l.tpd.tpe(id)) {
            Ty::Sym(Some(p), _) | Ty::TermRef(p, _) => p,
            _ => return None,
        };
        if let Some(o) = typer::selected_package_object(self.l.u, p, s) {
            return Some(Qualifier::This(o));
        }
        match *self.l.u.ty(p) {
            Ty::This(c) => self.l.u.class_symbol(c).map(Qualifier::This),
            Ty::Sym(_, m) if self.l.u.is_module(m) => Some(Qualifier::Module(m)),
            Ty::Sym(_, m) => self.returned_module(m).map(Qualifier::Module),
            _ => None,
        }
    }

    /// Determines the object member `m` of a class returns if it takes no parameters.
    fn returned_module(&mut self, m: SymbolId) -> Option<SymbolId> {
        if !self.l.u.symbol(m).owner.is_some_and(|o| self.l.u.is_class(o))
            || !self.l.u.symbol(m).kind.is_term()
        {
            return None;
        }
        let mut result = self.l.u.info(m);
        if let Some(method) = self.l.u.method(result) {
            if !method.params.is_empty() {
                return None;
            }
            result = method.result;
        }
        if let Ty::ByName(t) = *self.l.u.ty(result) {
            result = t;
        }
        if let Ty::Sym(_, o) = *self.l.u.ty(result)
            && self.l.u.is_module(o)
        {
            return Some(o);
        }
        let class = self.l.u.class_symbol(result).filter(|&c| self.l.u.is_module_class(c))?;
        self.l.u.source_module(class)
    }
}
