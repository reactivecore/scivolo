// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LazyVals.scala
//! Local lazy values of value classes, held as their underlying values as dotty's `LazyVals`
//! after erasure holds them.

use super::casts::{cast, type_of};
use super::lazy_trees::object;
use crate::Lower;
use crate::definitions::type_ref;
use names::nme;
use tasty::{Erased, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The value class type of a local lazy value, as its holder stores it.
pub struct Held {
    /// The value class.
    class: SymbolId,
    /// The parameter of the class.
    value: SymbolId,
    /// The type of the lazy value, e.g. `Box[Name]`.
    info: TypeId,
    /// The erasure of the underlying value, of `Box[Name]` the class `Name`.
    erased: Erased,
    /// A type erasing to `erased`; `Object` where that is a value class, whose type erases to its
    /// own underlying value.
    pub stored: TypeId,
}

impl Held {
    /// Determines how a lazy value of type `info` is held, if `info` is a value class; generic
    /// ones as their type arguments erase, `Box[Int]` as `Integer`.
    pub fn of(l: &mut Lower, info: TypeId) -> Option<Held> {
        let class = l.u.erased_value_class(info)?;
        let value = l.u.underlying(class).expect("a value class's value");
        let erased = l.u.erase(info).boxing_unit();
        let stored = match l.u.type_params(class).is_empty() {
            true => l.u.info(value),
            false => type_of(l, &erased),
        };
        let nested = l.u.erase_value(stored);
        let stored = if matches!(nested, Erased::Value(..)) { object(l) } else { stored };
        Some(Held { class, value, info, erased, stored })
    }

    /// `t.value` as stored, selected in the result of a block or the branches of an `if`.
    pub fn unwrapped(&self, l: &mut Lower, t: TNodeId) -> TNodeId {
        match *l.tpd.tree(t) {
            Tree::Block { stats, expr } => {
                let expr = self.unwrapped(l, expr);
                let node = l.tpd.get_mut(t);
                (node.tree, node.tpe) = (Tree::Block { stats, expr }, Some(self.stored));
                t
            }
            Tree::If { cond, thenp, elsep, inline } => {
                let (thenp, elsep) = (self.unwrapped(l, thenp), self.unwrapped(l, elsep));
                let node = l.tpd.get_mut(t);
                (node.tree, node.tpe) = (Tree::If { cond, thenp, elsep, inline }, Some(self.stored));
                t
            }
            _ => {
                let span = l.tpd.span(t);
                let t = super::adapt::unboxed_ascribed(l, t, self.info, span);
                self.value_of(l, t)
            }
        }
    }

    /// `t.value` of `t` of the value class, cast where its erased type is not the one stored.
    pub fn value_of(&self, l: &mut Lower, t: TNodeId) -> TNodeId {
        let span = l.tpd.span(t);
        let selected = l.select(t, self.value, span);
        l.tpd.get_mut(selected).tpe = Some(self.stored);
        let declared = l.u.erased_method_value(self.value).1;
        match l.u.type_params(self.class).is_empty() || declared == self.erased {
            true => selected,
            false => cast(l, selected, &self.erased),
        }
    }

    /// `new C(t)` for stored value `t` of value class `C`.
    pub fn wrapped(&self, l: &mut Lower, t: TNodeId) -> TNodeId {
        let span = l.tpd.span(t);
        let new = l.new_(self.class, span);
        let ctor = l.u.decls_named(self.class, nme::CONSTRUCTOR);
        let ctor = *ctor.first().expect("a value class's constructor");
        let fun = l.select(new, ctor, span);
        let tpe = match l.u.type_params(self.class).is_empty() {
            true => type_ref(l.u, self.class),
            false => self.info,
        };
        l.apply(fun, &[t], tpe, span)
    }
}
