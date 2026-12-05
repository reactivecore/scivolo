//! The primitive value classes' objects and their `box` and `unbox` methods, each resolved on
//! first use.

use super::member;
use crate::Lower;
use names::nme;
use tasty::{Kind, SymbolId, Universe};

/// A primitive value class: its erased letter, the class, its object and that object's `box` and
/// `unbox` methods.
#[derive(Clone, Copy)]
pub struct Primitive {
    pub letter: char,
    pub class: SymbolId,
    pub module: SymbolId,
    pub box_method: SymbolId,
    pub unbox_method: SymbolId,
}

/// The primitive value classes of package `scala` and their erased letters.
pub const PRIMITIVES: [(&str, char); 8] = [
    ("Boolean", 'z'),
    ("Char", 'c'),
    ("Byte", 'b'),
    ("Short", 's'),
    ("Int", 'i'),
    ("Long", 'j'),
    ("Float", 'f'),
    ("Double", 'd'),
];

/// The box class of the primitive of erased letter `c`.
pub fn boxed_class(c: char) -> Option<&'static str> {
    Some(match c {
        'z' => "java.lang.Boolean",
        'c' => "java.lang.Character",
        'b' => "java.lang.Byte",
        's' => "java.lang.Short",
        'i' => "java.lang.Integer",
        'j' => "java.lang.Long",
        'f' => "java.lang.Float",
        'd' => "java.lang.Double",
        _ => return None,
    })
}

/// The binary name of the primitive value class of erased letter `letter`.
pub fn primitive_class_name(letter: char) -> Option<String> {
    PRIMITIVES.iter().find(|&&(_, l)| l == letter).map(|(name, _)| format!("scala.{name}"))
}

impl Lower<'_> {
    /// The primitive of erased letter `letter`; `None` for another letter.
    pub fn primitive(&mut self, letter: char) -> Option<Primitive> {
        let i = PRIMITIVES.iter().position(|&(_, l)| l == letter)?;
        if let Some(p) = self.defs.primitives[i] {
            return Some(p);
        }
        let p = resolve(self.u, i).unwrap_or_else(|e| panic!("{e}"));
        self.defs.primitives[i] = Some(p);
        Some(p)
    }

    /// Tells whether `c` is one of the eight primitive value classes of package `scala`, without
    /// resolving their objects.
    pub fn is_primitive_class(&mut self, c: SymbolId) -> bool {
        let class = self.u.symbol(c);
        let named = class.kind == Kind::Class && PRIMITIVES.iter().any(|(n, _)| *n == class.name);
        named && class.owner == self.u.package("scala")
    }

    /// The primitive whose object's class declares method `m`.
    fn declaring_primitive(&mut self, m: SymbolId) -> Option<Primitive> {
        let class = self.u.symbol(self.u.symbol(m).owner?);
        let name = class.name.strip_suffix('$')?;
        let &(_, letter) = PRIMITIVES.iter().find(|(n, _)| *n == name)?;
        if class.owner != self.u.package("scala") {
            return None;
        }
        self.primitive(letter)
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
        let letters: Vec<char> = PRIMITIVES.iter().map(|&(_, l)| l).collect();
        letters.into_iter().filter_map(|l| self.primitive(l)).find(|p| p.class == c)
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

fn resolve(u: &mut Universe, i: usize) -> Result<Primitive, String> {
    let (name, letter) = PRIMITIVES[i];
    let scala = u.defn().scala;
    let module = member(u, scala, name, Kind::Val)?;
    let module_class = u.module_class(module).ok_or_else(|| format!("scala.{name}'s object missing"))?;
    let box_method = member(u, module_class, nme::BOX, Kind::Def)?;
    let unbox_method = member(u, module_class, nme::UNBOX, Kind::Def)?;
    let class = member(u, scala, name, Kind::Class)?;
    Ok(Primitive { letter, class, module, box_method, unbox_method })
}
