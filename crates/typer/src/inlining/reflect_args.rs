// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The arguments of an application `quotes.reflect` builds by its typer (`Select.overloaded`).

use super::Reflect;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::convert_to;
use tasty::TypeId;

impl Reflect<'_> {
    /// Converts literal `arg`, also a named one, to the number class of parameter type `formal`,
    /// as `1` to `1L` for a `Long`; gives any other `arg` back (dotty's `adaptConstant`).
    pub fn converted_literal(&mut self, arg: TNodeId, formal: TypeId) -> TNodeId {
        let span = self.tpd.span(arg);
        let value = match *self.tpd.tree(arg) {
            T::NamedArg { name, arg: inner } => {
                let converted = self.converted_literal(inner, formal);
                let tpe = self.tpd.get(converted).tpe;
                return match converted == inner {
                    true => arg,
                    false => self.tpd.node(T::NamedArg { name, arg: converted }, span, tpe, None),
                };
            }
            T::Literal { ref value } => value.clone(),
            _ => return arg,
        };
        let formal = self.u.by_name(formal).unwrap_or(formal);
        let formal = self.u.dealias(formal);
        let Some(class) = self.u.class_symbol(formal) else { return arg };
        let converted = convert_to(&value, &self.u.full_name(class));
        let Some(converted) = converted.filter(|c| c.tag() != value.tag()) else { return arg };
        let Ok(tpe) = self.build().map(|mut b| b.literal_type(&converted)) else { return arg };
        self.tpd.node(T::Literal { value: converted }, span, Some(tpe), None)
    }

    /// Gives function value `arg`, a block of its method and its closure, the single abstract
    /// method type `parent` (dotty's `toSAM`); any other `arg` stays.
    pub fn as_sam(&mut self, arg: TNodeId, parent: TypeId) -> TNodeId {
        let T::Block { stats, expr } = *self.tpd.tree(arg) else { return arg };
        let T::Closure { env, meth, tpt: None } = *self.tpd.tree(expr) else { return arg };
        let tpt = Some(self.type_tree(parent));
        let span = self.tpd.span(expr);
        let closure = self.tpd.node(T::Closure { env, meth, tpt }, span, Some(parent), None);
        let span = self.tpd.span(arg);
        self.tpd.node(T::Block { stats, expr: closure }, span, Some(parent), None)
    }

    /// Packs `elems` into the argument of a repeated parameter of element type `elem`:
    /// `Typed(Repeated(elems, elem), <repeated>[elem])` (dotty's `makeVarArg`).
    pub fn vararg(&mut self, elems: &[TNodeId], elem: TypeId) -> TNodeId {
        let elemtpt = self.type_tree(elem);
        let seq = self.repeated(elems, elemtpt);
        let class = self.u.repeated_class();
        let repeated = self.u.intern_applied(class, &[elem]);
        let tpt = self.type_tree(repeated);
        self.typed(seq, tpt)
    }
}
