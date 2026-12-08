//! The primitive value classes' objects and their `box` and `unbox` methods, each resolved on
//! first use.

use super::member;
use crate::Lower;
use names::nme;
use tasty::defn::PrimitiveClass;
use tasty::{Erased, Kind, SymbolId, Universe};

/// A primitive value class: its table entry, the class, its object and that object's `box` and
/// `unbox` methods.
#[derive(Clone, Copy)]
pub struct Primitive {
    pub entry: &'static PrimitiveClass,
    pub class: SymbolId,
    pub module: SymbolId,
    pub box_method: SymbolId,
    pub unbox_method: SymbolId,
}

impl Lower<'_> {
    /// The primitive of class `class`.
    pub fn primitive(&mut self, class: &PrimitiveClass) -> Primitive {
        let i = PrimitiveClass::ALL.iter().position(|p| p == class).expect("a class of the table");
        if let Some(p) = self.defs.primitives[i] {
            return p;
        }
        let p = resolve(self.u, &PrimitiveClass::ALL[i]).unwrap_or_else(|e| panic!("{e}"));
        self.defs.primitives[i] = Some(p);
        p
    }

    /// The primitive of erasure `e`; `None` for another erasure, Scala Native's raw types
    /// included.
    pub fn erased_primitive(&mut self, e: &Erased) -> Option<Primitive> {
        Some(self.primitive(e.primitive_class()?))
    }

    /// Tells whether `c` is one of the eight primitive value classes of package `scala`, without
    /// resolving their objects.
    pub fn is_primitive_class(&mut self, c: SymbolId) -> bool {
        self.u.primitive_class(c).is_some()
    }

    /// The primitive whose object's class declares method `m`.
    fn declaring_primitive(&mut self, m: SymbolId) -> Option<Primitive> {
        let class = self.u.symbol(self.u.symbol(m).owner?);
        let name = class.name.strip_suffix('$')?;
        let p = PrimitiveClass::ALL.iter().find(|p| p.name == name)?;
        if class.owner != self.u.package("scala") {
            return None;
        }
        Some(self.primitive(p))
    }

    pub fn is_box(&mut self, m: SymbolId) -> bool {
        self.u.symbol(m).name == nme::BOX && self.declaring_primitive(m).is_some_and(|p| p.box_method == m)
    }

    /// The primitive whose `unbox` method `m` is.
    pub fn unboxed_by(&mut self, m: SymbolId) -> Option<Primitive> {
        if self.u.symbol(m).name != nme::UNBOX {
            return None;
        }
        self.declaring_primitive(m).filter(|p| p.unbox_method == m)
    }

    /// Determines the primitive whose class is `c`, but `Unit`'s.
    pub fn primitive_of_class(&mut self, c: SymbolId) -> Option<Primitive> {
        PrimitiveClass::ALL.iter().map(|p| self.primitive(p)).find(|p| p.class == c)
    }

    /// Tells whether `s` is `BoxedUnit.UNIT`.
    pub fn is_boxed_unit_value(&self, s: SymbolId) -> bool {
        s == self.defs.boxed_unit_unit
    }

    /// Tells whether `s` is `BoxedUnit.TYPE`, the class of `void`.
    pub fn is_boxed_unit_type(&self, s: SymbolId) -> bool {
        let unit = self.defs.boxed_unit_unit;
        s != unit
            && self.u.symbol(s).owner == self.u.symbol(unit).owner
            && self.u.symbol(s).name == BOXED_UNIT_TYPE
    }
}

/// The name of `BoxedUnit.TYPE`.
const BOXED_UNIT_TYPE: &str = "TYPE";

fn resolve(u: &mut Universe, entry: &'static PrimitiveClass) -> Result<Primitive, String> {
    let name = entry.name;
    let scala = u.defn().scala;
    let module = member(u, scala, name, Kind::Val)?;
    let module_class = u.module_class(module).ok_or_else(|| format!("scala.{name}'s object missing"))?;
    let box_method = member(u, module_class, nme::BOX, Kind::Def)?;
    let unbox_method = member(u, module_class, nme::UNBOX, Kind::Def)?;
    let class = member(u, scala, name, Kind::Class)?;
    Ok(Primitive { entry, class, module, box_method, unbox_method })
}
