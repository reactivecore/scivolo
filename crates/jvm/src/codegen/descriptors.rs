// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeUtils.scala
//! The internal names and descriptors of classes, fields and methods.

use lower::jdk_class_name;
use tasty::{Erased, SymbolId, Type, Universe};

/// The descriptor of `Nothing`'s values.
pub const NOTHING: &str = "Lscala/runtime/Nothing$;";

/// The descriptor of `Null`'s values.
pub const NULL: &str = "Lscala/runtime/Null$;";

/// The descriptor of `Object`.
pub const OBJECT: &str = "Ljava/lang/Object;";

/// Builds the internal name of the class of binary name `binary`, as the JDK names it.
pub fn internal(binary: &str) -> String {
    let mut out = String::with_capacity(binary.len());
    push_internal(binary, &mut out);
    out
}

/// Appends the internal name of the class of binary name `binary` to `out`.
fn push_internal(binary: &str, out: &mut String) {
    match binary {
        "scala.Any" | "scala.AnyRef" => out.push_str("java/lang/Object"),
        _ => out.extend(jdk_class_name(binary).chars().map(|c| if c == '.' { '/' } else { c })),
    }
}

/// Builds the field descriptor `L…;` of the class of internal name `internal`.
pub fn class_descriptor(internal: &str) -> String {
    format!("L{internal};")
}

/// Builds the field descriptor of erased type `e`.
pub fn descriptor(e: &Erased) -> String {
    let mut out = String::new();
    push_descriptor(e, &mut out);
    out
}

/// Appends the field descriptor of erased type `e` to `out`.
fn push_descriptor(e: &Erased, out: &mut String) {
    match e {
        Erased::Prim(c) => out.push(match c {
            'z' => 'Z',
            'c' => 'C',
            'b' => 'B',
            's' => 'S',
            'i' => 'I',
            'j' => 'J',
            'f' => 'F',
            _ => 'D',
        }),
        Erased::Unit => out.push('V'),
        Erased::Nothing => out.push_str(NOTHING),
        Erased::Null => out.push_str(NULL),
        Erased::Class(name) | Erased::Value(name, _) => {
            out.push('L');
            push_internal(name, out);
            out.push(';');
        }
        Erased::Array(elem) => {
            out.push('[');
            push_descriptor(elem, out);
        }
    }
}

/// Builds the internal name of a class or array type of erased type `e`, as `ldc` and `new` take
/// it.
pub fn class_internal(e: &Erased) -> String {
    match e {
        Erased::Class(name) | Erased::Value(name, _) => internal(name),
        Erased::Nothing => "scala/runtime/Nothing$".into(),
        Erased::Null => "scala/runtime/Null$".into(),
        e => descriptor(e),
    }
}

/// Determines the class whose `TYPE` field holds the class of primitive erased type `e`.
pub fn primitive_box(e: &Erased) -> Option<&'static str> {
    let Erased::Prim(c) = e else { return (*e == Erased::Unit).then_some("java/lang/Void") };
    Some(match c {
        'z' => "java/lang/Boolean",
        'c' => "java/lang/Character",
        'b' => "java/lang/Byte",
        's' => "java/lang/Short",
        'i' => "java/lang/Integer",
        'j' => "java/lang/Long",
        'f' => "java/lang/Float",
        _ => "java/lang/Double",
    })
}

/// Builds the method descriptor `(params)result` of parameter descriptors `params` and result
/// descriptor `result`.
pub fn method_type(params: &str, result: &str) -> String {
    format!("({params}){result}")
}

/// Builds the descriptor of a static method taking an instance of the class of internal name
/// `owner` before the parameters of method descriptor `desc`.
pub fn with_receiver(owner: &str, desc: &str) -> String {
    format!("({}{}", class_descriptor(owner), &desc[1..])
}

/// Builds the method descriptor of method `m`; `V` as the result of a constructor.
pub fn method_descriptor(u: &mut Universe, m: SymbolId) -> String {
    let (params, result) = u.erased_method(m);
    let result = if u.is_constructor(m) { Erased::Unit } else { result };
    let mut desc = String::from("(");
    params.iter().for_each(|p| push_descriptor(p, &mut desc));
    desc.push(')');
    push_descriptor(&result, &mut desc);
    desc
}

/// Determines the `LocalVariableTable` descriptor of method parameter `p` bound to a slot of
/// descriptor `slot`: in Scala 2 code, for an intersection type, the erasure of `p`'s type, whose
/// type parameters are abstract types rather than their bounds (dotty's `symInfoTK`), else `slot`.
pub fn param_local_descriptor(u: &mut Universe, p: SymbolId, slot: &str) -> String {
    let info = u.info(p);
    let info = u.dealias(info);
    let scala2 = u.symbol(p).owner.is_some_and(|m| u.erased_as_scala2(m));
    if !scala2 || !matches!(u.ty(info), Type::And(..)) {
        return slot.to_owned();
    }
    let previous = u.set_scala2_erasure(true);
    let erased = u.erase_symbol(p);
    u.set_scala2_erasure(previous);
    descriptor(&erased)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(name: &str) -> Erased {
        Erased::Class(name.into())
    }

    fn array(e: Erased) -> Erased {
        Erased::Array(Box::new(e))
    }

    #[test]
    fn descriptors_per_erased_shape() {
        let meter = Erased::Value("units.Meter".into(), Box::new(Erased::Prim('d')));
        let table = [
            (Erased::Prim('z'), "Z", None, Some("java/lang/Boolean")),
            (Erased::Prim('c'), "C", None, Some("java/lang/Character")),
            (Erased::Prim('b'), "B", None, Some("java/lang/Byte")),
            (Erased::Prim('s'), "S", None, Some("java/lang/Short")),
            (Erased::Prim('i'), "I", None, Some("java/lang/Integer")),
            (Erased::Prim('j'), "J", None, Some("java/lang/Long")),
            (Erased::Prim('f'), "F", None, Some("java/lang/Float")),
            (Erased::Prim('d'), "D", None, Some("java/lang/Double")),
            (Erased::Unit, "V", None, Some("java/lang/Void")),
            (Erased::Nothing, "Lscala/runtime/Nothing$;", Some("scala/runtime/Nothing$"), None),
            (Erased::Null, "Lscala/runtime/Null$;", Some("scala/runtime/Null$"), None),
            (class("scala.Any"), "Ljava/lang/Object;", Some("java/lang/Object"), None),
            (class("scala.AnyRef"), "Ljava/lang/Object;", Some("java/lang/Object"), None),
            (class("java.lang._String"), "Ljava/lang/String;", Some("java/lang/String"), None),
            (class("scala.Predef$"), "Lscala/Predef$;", Some("scala/Predef$"), None),
            (class("a.Outer$Inner"), "La/Outer$Inner;", Some("a/Outer$Inner"), None),
            (meter, "Lunits/Meter;", Some("units/Meter"), None),
            (array(Erased::Prim('i')), "[I", Some("[I"), None),
            (array(array(class("scala.Any"))), "[[Ljava/lang/Object;", Some("[[Ljava/lang/Object;"), None),
            (array(class("java.lang._String")), "[Ljava/lang/String;", Some("[Ljava/lang/String;"), None),
        ];
        for (e, desc, class_name, boxed) in table {
            assert_eq!(descriptor(&e), desc, "{e:?}");
            if let Some(class_name) = class_name {
                assert_eq!(class_internal(&e), class_name, "{e:?}");
            }
            assert_eq!(primitive_box(&e), boxed, "{e:?}");
        }
    }

    #[test]
    fn receivers_come_first() {
        assert_eq!(with_receiver("p/T", "(IJ)V"), "(Lp/T;IJ)V");
        assert_eq!(with_receiver("p/T", "()Ljava/lang/String;"), "(Lp/T;)Ljava/lang/String;");
        assert_eq!(method_type("[ILjava/lang/Object;", "Z"), "([ILjava/lang/Object;)Z");
    }
}
