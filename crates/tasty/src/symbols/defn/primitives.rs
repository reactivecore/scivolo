// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala

use crate::symbols::{Kind, SymbolId, Universe};

/// The name of class `scala.Unit`.
pub const UNIT_NAME: &str = "Unit";

/// A primitive value class of package `scala` other than `Unit`: its name, its erased letter, its
/// JVM descriptor and its box class of `java.lang`.
#[derive(Clone, Copy)]
pub struct PrimitiveClass {
    pub name: &'static str,
    pub letter: char,
    pub descriptor: u8,
    pub boxed: &'static str,
}

impl PrimitiveClass {
    pub const BOOLEAN: PrimitiveClass = PrimitiveClass::new("Boolean", 'z', b'Z', "Boolean");
    pub const CHAR: PrimitiveClass = PrimitiveClass::new("Char", 'c', b'C', "Character");
    pub const BYTE: PrimitiveClass = PrimitiveClass::new("Byte", 'b', b'B', "Byte");
    pub const SHORT: PrimitiveClass = PrimitiveClass::new("Short", 's', b'S', "Short");
    pub const INT: PrimitiveClass = PrimitiveClass::new("Int", 'i', b'I', "Integer");
    pub const LONG: PrimitiveClass = PrimitiveClass::new("Long", 'j', b'J', "Long");
    pub const FLOAT: PrimitiveClass = PrimitiveClass::new("Float", 'f', b'F', "Float");
    pub const DOUBLE: PrimitiveClass = PrimitiveClass::new("Double", 'd', b'D', "Double");

    /// The eight classes in dotty's order of `ScalaValueClasses`.
    pub const ALL: &[PrimitiveClass; 8] = &[
        Self::BOOLEAN,
        Self::CHAR,
        Self::BYTE,
        Self::SHORT,
        Self::INT,
        Self::LONG,
        Self::FLOAT,
        Self::DOUBLE,
    ];

    const fn new(name: &'static str, letter: char, descriptor: u8, boxed: &'static str) -> PrimitiveClass {
        PrimitiveClass { name, letter, descriptor, boxed }
    }

    /// Finds the class of erased letter `letter`.
    pub fn of_letter(letter: char) -> Option<&'static PrimitiveClass> {
        Self::ALL.iter().find(|p| p.letter == letter)
    }
}

impl Universe {
    /// Determines whether `c` is a primitive value class of package `scala`, `Unit` included
    /// (dotty's `isPrimitiveValueClass`).
    pub fn is_primitive_value_class(&self, c: SymbolId) -> bool {
        let s = self.symbol(c);
        s.kind == Kind::Class
            && s.owner == Some(self.defn().scala)
            && (s.name == UNIT_NAME || PrimitiveClass::ALL.iter().any(|p| p.name == s.name))
    }
}
