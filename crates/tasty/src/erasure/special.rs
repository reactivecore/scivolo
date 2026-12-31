// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! Classes the compiler defines itself or erases specially, and the erasure of constants.

use super::Erased;
use crate::Universe;
use crate::defn::{OBJECT, PrimitiveClass, RAW_PTR, RAW_SIZE};
use names::tpnme;

impl Erased {
    /// Finds the primitive value class of this erasure; `None` for `Unit` and the raw types.
    pub fn primitive_class(&self) -> Option<&'static PrimitiveClass> {
        match *self {
            Erased::Prim(p) => Some(p),
            _ => None,
        }
    }

    /// Determines whether this is a primitive other than `Unit`, Scala Native's raw types included.
    pub fn is_primitive(&self) -> bool {
        matches!(self, Erased::Prim(_) | Erased::RawPtr | Erased::RawSize)
    }

    /// Names the class of a primitive or raw type, e.g. `scala.Int`.
    pub fn primitive_full_name(&self) -> Option<&'static str> {
        match *self {
            Erased::Prim(p) => Some(p.full_name),
            Erased::RawPtr => Some(RAW_PTR),
            Erased::RawSize => Some(RAW_SIZE),
            _ => None,
        }
    }
}

/// The erasure of a class by its qualified name, if it is special.
pub fn special(full: &str) -> Option<Erased> {
    if let Some(p) = PrimitiveClass::of_full_name(full) {
        return Some(Erased::Prim(p));
    }
    Some(match full {
        RAW_PTR => Erased::RawPtr,
        RAW_SIZE => Erased::RawSize,
        "scala.Unit" => Erased::Unit,
        "scala.Nothing" => Erased::Nothing,
        "scala.Null" => Erased::Null,
        "scala.Any" | "scala.AnyVal" | "scala.AnyRef" | "scala.Matchable" | "scala.Singleton"
        | "scala.AnyKind" | "java.lang.Object" | "scala.caps.Pure" | "scala.*:" => {
            Erased::Class(OBJECT.into())
        }
        "scala.<repeated>" => Erased::Class("scala.collection.immutable.Seq".into()),
        "scala.Tuple" | "scala.NonEmptyTuple" => Erased::Class("scala.Product".into()),
        _ => return function(full),
    })
}

impl Universe {
    /// Determines the erasure of class `full` if it is special; on the JVM, Scala Native's
    /// `RawPtr` and `RawSize` are ordinary classes.
    pub fn special_class(&self, full: &str) -> Option<Erased> {
        special(full).filter(|e| !(self.targets_jvm() && matches!(e, Erased::RawPtr | Erased::RawSize)))
    }
}

/// `FunctionN`, `ContextFunctionN` and their `Impure` forms: `FunctionN`, or `FunctionXXL` above
/// 22 parameters.
fn function(full: &str) -> Option<Erased> {
    let name = full.strip_prefix("scala.")?;
    let name = name.strip_prefix("Impure").unwrap_or(name);
    let name = name.strip_prefix("Context").unwrap_or(name);
    let arity: u32 = name.strip_prefix(tpnme::FUNCTION)?.parse().ok()?;
    let xxl = arity as usize > crate::MAX_IMPLEMENTED_ARITY;
    let class = if xxl { "scala.runtime.FunctionXXL".into() } else { format!("scala.Function{arity}") };
    (class != full || xxl).then_some(Erased::Class(class))
}

/// Replaces primitive `e` by its box class, Scala Native's `RawPtr` and `RawSize` by `Object`.
pub fn boxed(e: Erased) -> Erased {
    match e {
        Erased::Prim(p) => Erased::Class(p.boxed.into()),
        Erased::RawPtr | Erased::RawSize => Erased::object(),
        e => e,
    }
}

/// The erasure of a tuple of `arity` elements: `TupleN`, or `TupleXXL` above 22.
pub fn tuple(arity: usize) -> Erased {
    match arity {
        0 => Erased::Class("scala.Tuple$package$EmptyTuple$".into()),
        1..=22 => Erased::Class(format!("scala.Tuple{arity}")),
        _ => Erased::Class("scala.runtime.TupleXXL".into()),
    }
}

/// The classes a JVM array of any type bounded by them could not hold all values of.
pub const UNBOUNDED: [&str; 4] = ["scala.Any", "scala.AnyVal", "scala.Matchable", "scala.Singleton"];

pub fn constant(tag: u8) -> Erased {
    use crate::tags::{
        BYTEconst, CHARconst, CLASSconst, DOUBLEconst, FALSEconst, FLOATconst, INTconst, LONGconst,
        NULLconst, SHORTconst, STRINGconst, TRUEconst, UNITconst,
    };
    match tag {
        TRUEconst | FALSEconst => Erased::Prim(&PrimitiveClass::BOOLEAN),
        BYTEconst => Erased::Prim(&PrimitiveClass::BYTE),
        SHORTconst => Erased::Prim(&PrimitiveClass::SHORT),
        CHARconst => Erased::Prim(&PrimitiveClass::CHAR),
        INTconst => Erased::Prim(&PrimitiveClass::INT),
        LONGconst => Erased::Prim(&PrimitiveClass::LONG),
        FLOATconst => Erased::Prim(&PrimitiveClass::FLOAT),
        DOUBLEconst => Erased::Prim(&PrimitiveClass::DOUBLE),
        UNITconst => Erased::Unit,
        NULLconst => Erased::Null,
        STRINGconst => Erased::string(),
        CLASSconst => Erased::Class("java.lang.Class".into()),
        _ => Erased::Class(OBJECT.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_and_tuples() {
        assert_eq!(special("scala.ImpureFunction1"), Some(Erased::Class("scala.Function1".into())));
        assert_eq!(special("scala.ContextFunction2"), Some(Erased::Class("scala.Function2".into())));
        assert_eq!(special("scala.Function23"), Some(Erased::Class("scala.runtime.FunctionXXL".into())));
        assert_eq!(special("scala.Function1"), None);
        assert_eq!(tuple(2), Erased::Class("scala.Tuple2".into()));
    }
}
