// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala

use super::BOXED_UNIT;
use crate::symbols::{Kind, SymbolId, Universe};

/// The name of class `scala.Unit`.
pub const UNIT_NAME: &str = "Unit";

/// A primitive value class of package `scala` other than `Unit`: its name and full name, its
/// JVM descriptor and the full name of its box class of `java.lang`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PrimitiveClass {
    pub name: &'static str,
    pub full_name: &'static str,
    pub descriptor: u8,
    pub boxed: &'static str,
}

impl PrimitiveClass {
    pub const BOOLEAN: PrimitiveClass = Self::new("Boolean", "scala.Boolean", b'Z', "java.lang.Boolean");
    pub const CHAR: PrimitiveClass = Self::new("Char", "scala.Char", b'C', "java.lang.Character");
    pub const BYTE: PrimitiveClass = Self::new("Byte", "scala.Byte", b'B', "java.lang.Byte");
    pub const SHORT: PrimitiveClass = Self::new("Short", "scala.Short", b'S', "java.lang.Short");
    pub const INT: PrimitiveClass = Self::new("Int", "scala.Int", b'I', "java.lang.Integer");
    pub const LONG: PrimitiveClass = Self::new("Long", "scala.Long", b'J', "java.lang.Long");
    pub const FLOAT: PrimitiveClass = Self::new("Float", "scala.Float", b'F', "java.lang.Float");
    pub const DOUBLE: PrimitiveClass = Self::new("Double", "scala.Double", b'D', "java.lang.Double");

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

    const fn new(
        name: &'static str,
        full_name: &'static str,
        descriptor: u8,
        boxed: &'static str,
    ) -> PrimitiveClass {
        PrimitiveClass { name, full_name, descriptor, boxed }
    }

    /// Finds the class of JVM descriptor `descriptor`, e.g. `I`.
    pub fn of_descriptor(descriptor: u8) -> Option<&'static PrimitiveClass> {
        Self::ALL.iter().find(|p| p.descriptor == descriptor)
    }

    /// Finds the class of full name `full`, e.g. `scala.Int`.
    pub fn of_full_name(full: &str) -> Option<&'static PrimitiveClass> {
        Self::ALL.iter().find(|p| p.full_name == full)
    }

    /// Finds the class whose box class has full name `full`, e.g. `java.lang.Integer`.
    pub fn of_boxed(full: &str) -> Option<&'static PrimitiveClass> {
        Self::ALL.iter().find(|p| p.boxed == full)
    }

    /// Determines whether full name `full` names a numeric value class, `Char` included, or its
    /// box class (dotty's `ScalaNumericValueClasses` and `ScalaNumericBoxedClasses`).
    pub fn is_numeric_or_boxed(full: &str) -> bool {
        let p = Self::of_full_name(full).or_else(|| Self::of_boxed(full));
        p.is_some_and(|p| *p != Self::BOOLEAN)
    }

    /// Names the box class without its package: `Integer`.
    pub fn boxed_simple_name(&self) -> &'static str {
        self.boxed.trim_start_matches("java.lang.")
    }
}

impl Universe {
    /// Determines whether `c` is a primitive value class of package `scala`, `Unit` included
    /// (dotty's `isPrimitiveValueClass`).
    pub fn is_primitive_value_class(&self, c: SymbolId) -> bool {
        self.primitive_class(c).is_some() || self.is_in_scala(c, UNIT_NAME)
    }

    /// Finds the table entry of primitive value class `c`, `Unit` excluded.
    pub fn primitive_class(&self, c: SymbolId) -> Option<&'static PrimitiveClass> {
        PrimitiveClass::ALL.iter().find(|p| self.is_in_scala(c, p.name))
    }

    /// Determines whether `c` is a primitive value class other than `Boolean` and `Unit`
    /// (dotty's `isNumericValueClass`).
    pub fn is_numeric_value_class(&self, c: SymbolId) -> bool {
        self.primitive_class(c).is_some_and(|p| p.name != PrimitiveClass::BOOLEAN.name)
    }

    /// Names the class boxing the values of primitive value class `c`: `java.lang.Integer`,
    /// `scala.runtime.BoxedUnit` (dotty's `boxedClass`).
    pub fn boxed_class_name(&self, c: SymbolId) -> Option<String> {
        match self.primitive_class(c) {
            Some(p) => Some(p.boxed.to_owned()),
            None => self.is_in_scala(c, UNIT_NAME).then(|| BOXED_UNIT.to_owned()),
        }
    }

    fn is_in_scala(&self, c: SymbolId, name: &str) -> bool {
        let s = self.symbol(c);
        s.kind == Kind::Class && s.owner == Some(self.defn().scala) && s.name == name
    }
}
