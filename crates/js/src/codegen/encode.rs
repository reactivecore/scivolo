// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSEncoding.scala
//! The IR names and types of classes, methods, fields and erased types.

use super::{Gen, ir};
use lower::Result;
use names::{name_kinds, nme};
use sjsir::{
    ArrayTypeRef, BaseTypeRef, ClassIdent, ClassName, FieldIdent, FieldName, MethodIdent, MethodName,
    OriginalName, Position, PrimRef, SimpleFieldName, SimpleMethodName, Type, TypeRef,
};
use tasty::{Erased, SymbolId};

/// The IR name of `scala.Nothing` as a class.
pub const NOTHING_CLASS: &str = "scala.runtime.Nothing$";
/// The IR name of `scala.Null` as a class.
pub const NULL_CLASS: &str = "scala.runtime.Null$";
/// The IR name of boxed units.
pub const BOXED_UNIT_CLASS: &str = "java.lang.Void";

/// Determines the IR name of the class of binary name `binary` (dotty's `encodeClassName`):
/// `scala.Any` and `scala.AnyRef` are `java.lang.Object`, `BoxedUnit` is `java.lang.Void`,
/// `Nothing` and `Null` their runtime classes, a JDK class of javalib the JDK's name.
pub fn class_name_of(binary: &str) -> String {
    match binary {
        "scala.Any" | "scala.AnyRef" => sjsir::OBJECT_CLASS.into(),
        tasty::defn::BOXED_UNIT => BOXED_UNIT_CLASS.into(),
        "scala.Nothing" => NOTHING_CLASS.into(),
        "scala.Null" => NULL_CLASS.into(),
        _ => lower::jdk_class_name(binary),
    }
}

/// Converts erased type `e` to an IR type (dotty's `toIRType`).
pub fn ir_type(e: &Erased) -> Result<Type> {
    Ok(match e {
        Erased::Prim(c) => prim(*c)?.1,
        Erased::Unit => Type::Void,
        Erased::Nothing => Type::Nothing,
        Erased::Null => Type::Null,
        Erased::Class(c) => match class_name_of(c) {
            n if n == sjsir::OBJECT_CLASS => Type::Any,
            n => Type::Class { name: ir(ClassName::new(n))?, nullable: true, exact: false },
        },
        Erased::Array(_) => {
            let TypeRef::Array(type_ref) = type_ref(e)? else { unreachable!("an array") };
            Type::Array { type_ref, nullable: true, exact: false }
        }
        Erased::Value(_, underlying) => ir_type(underlying)?,
    })
}

/// Converts erased type `e` to a type reference, as `classOf` and arrays take it (dotty's
/// `toTypeRef`).
pub fn type_ref(e: &Erased) -> Result<TypeRef> {
    Ok(match e {
        Erased::Prim(c) => TypeRef::Prim(prim(*c)?.0),
        Erased::Unit => TypeRef::VOID,
        Erased::Nothing => TypeRef::Class(ir(ClassName::new(NOTHING_CLASS))?),
        Erased::Null => TypeRef::Class(ir(ClassName::new(NULL_CLASS))?),
        Erased::Class(c) => TypeRef::Class(ir(ClassName::new(class_name_of(c)))?),
        Erased::Array(elem) => {
            let base = match type_ref(elem)? {
                TypeRef::Prim(p) => ArrayTypeRef { base: BaseTypeRef::Prim(p), dimensions: 1 },
                TypeRef::Class(c) => ArrayTypeRef { base: BaseTypeRef::Class(c), dimensions: 1 },
                TypeRef::Array(a) => ArrayTypeRef { dimensions: a.dimensions + 1, ..a },
            };
            TypeRef::Array(base)
        }
        Erased::Value(_, underlying) => type_ref(underlying)?,
    })
}

/// Converts erased type `e` to a type reference in a method signature, `Nothing` and `Null` the
/// primitive references (dotty's `paramOrResultTypeRef`).
pub fn signature_type_ref(e: &Erased) -> Result<TypeRef> {
    Ok(match e {
        Erased::Nothing => TypeRef::Prim(PrimRef::Nothing),
        Erased::Null => TypeRef::Prim(PrimRef::Null),
        Erased::Value(_, underlying) => signature_type_ref(underlying)?,
        e => type_ref(e)?,
    })
}

/// Determines the type reference and IR type of the primitive of erasure letter `c`.
fn prim(c: char) -> Result<(PrimRef, Type)> {
    Ok(match c {
        'z' => (PrimRef::Boolean, Type::Boolean),
        'c' => (PrimRef::Char, Type::Char),
        'b' => (PrimRef::Byte, Type::Byte),
        's' => (PrimRef::Short, Type::Short),
        'i' => (PrimRef::Int, Type::Int),
        'j' => (PrimRef::Long, Type::Long),
        'f' => (PrimRef::Float, Type::Float),
        'd' => (PrimRef::Double, Type::Double),
        _ => return super::unsupported(syntax::ast::Span::NONE, "Scala Native's raw types on Scala.js"),
    })
}

/// Determines the name a member named `name` of the class of binary name `owner` had in the
/// source, if its IR name differs: the name before its expansion by the class's name, a trait
/// setter's with its suffix `_$eq` (dotty's `SyntheticSetterName`), unless it is the encoded name
/// (dotty's `originalNameOf`).
pub fn original_name(name: &str, owner: &str) -> OriginalName {
    if [nme::CONSTRUCTOR, nme::STATIC_CONSTRUCTOR].contains(&name) {
        return None;
    }
    let original = match name.contains(name_kinds::TRAIT_SETTER_SEPARATOR) {
        true => {
            let getter = name.strip_suffix(name_kinds::SETTER_SUFFIX).unwrap_or(name);
            format!("{getter}{}", tasty::encode(name_kinds::SETTER_SUFFIX))
        }
        false => unexpanded(name, owner).to_owned(),
    };
    (original != tasty::encode(name)).then(|| original.into())
}

/// Strips from `name` the prefix of its expansion by the class of binary name `owner`, its
/// flat name followed by `$$`, else up to the first `$$` that of a local class (with `$_$`) or
/// of the trait of a super accessor (dotty's `unexpandedName`).
fn unexpanded<'n>(name: &'n str, owner: &str) -> &'n str {
    let prefix = format!("{}{}", owner.replace('.', "$"), name_kinds::EXPAND_SEPARATOR);
    let local = format!("${}", name_kinds::TERM_FILLER);
    let other = || {
        let (p, n) = name.split_once(name_kinds::EXPAND_SEPARATOR)?;
        (p.contains(local.as_str()) || n.starts_with(name_kinds::SUPER_PREFIX)).then_some(n)
    };
    name.strip_prefix(prefix.as_str()).or_else(other).unwrap_or(name)
}

impl Gen<'_, '_> {
    /// Determines the IR name of class `c` (dotty's `encodeClassName`): of a Java object, its
    /// class's.
    pub fn class_name(&mut self, c: SymbolId) -> Result<ClassName> {
        let java = self.l.u.is_java_defined(c) || lower::is_jdk_object(self.l.u, c);
        let binary = self.l.u.binary_name(c);
        let binary = match self.l.u.is_module_class(c) && java {
            true => binary.strip_suffix('$').unwrap_or(&binary).to_owned(),
            false => binary,
        };
        ir(ClassName::new(class_name_of(&binary)))
    }

    /// Builds the identifier of class `c` at `pos`.
    pub fn class_ident(&mut self, c: SymbolId, pos: &Position) -> Result<ClassIdent> {
        Ok(ClassIdent { name: self.class_name(c)?, pos: pos.clone() })
    }

    /// Determines the IR type of instances of class `c` (dotty's `encodeClassType`).
    pub fn class_type(&mut self, c: SymbolId) -> Result<Type> {
        let name = self.class_name(c)?;
        Ok(match name.as_str() == sjsir::OBJECT_CLASS {
            true => Type::Any,
            false => Type::Class { name, nullable: true, exact: false },
        })
    }

    /// Determines the IR name of method `m` (dotty's `encodeMethodSym`): its erased parameter
    /// types and result, `<init>` for a class constructor, `$init$` for a trait's.
    pub fn method_name(&mut self, m: SymbolId) -> Result<MethodName> {
        let (params, result) = self.l.u.erased_method(m);
        let params = params.iter().map(signature_type_ref).collect::<Result<Vec<_>>>()?;
        let constructor = self.l.u.is_constructor(m);
        let result = if constructor { TypeRef::VOID } else { signature_type_ref(&result)? };
        let simple = match constructor {
            true if self.l.u.symbol(m).owner.is_some_and(|o| self.l.u.is_trait(o)) => {
                nme::TRAIT_CONSTRUCTOR.into()
            }
            true => nme::CONSTRUCTOR.into(),
            false => self.encoded_name(m),
        };
        ir(MethodName::new(ir(SimpleMethodName::new(simple))?, params, result))
    }

    /// Builds the identifier of method `m` at `pos`.
    pub fn method_ident(&mut self, m: SymbolId, pos: &Position) -> Result<MethodIdent> {
        Ok(MethodIdent { name: self.method_name(m)?, pos: pos.clone() })
    }

    /// Tells whether `m` is the constructor of a class, not a trait's initializer (dotty's
    /// `isClassConstructor`).
    pub fn is_class_constructor(&self, m: SymbolId) -> bool {
        let trait_owned = self.l.u.symbol(m).owner.is_some_and(|o| self.l.u.is_trait(o));
        self.l.u.is_constructor(m) && !trait_owned
    }

    /// Determines the IR name of field `f` (dotty's `encodeFieldSym`).
    pub fn field_ident(&mut self, f: SymbolId, pos: &Position) -> Result<FieldIdent> {
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        let class_name = self.class_name(owner)?;
        let simple = self.encoded_name(f);
        let simple = ir(SimpleFieldName::new(simple.trim_end_matches(' ')))?;
        Ok(FieldIdent { name: FieldName::new(class_name, simple), pos: pos.clone() })
    }

    /// Encodes the name of `s` (dotty's `mangledString`): its `@targetName`, else its name.
    pub fn encoded_name(&self, s: SymbolId) -> String {
        let sym = self.l.u.symbol(s);
        tasty::encode(sym.target.as_deref().unwrap_or(&sym.name))
    }

    /// Determines the name `s` had in the source, if its IR name differs; of a mixin accessor or
    /// forwarder, as a member of the trait it copies.
    pub fn original_name_of(&self, s: SymbolId) -> OriginalName {
        let from = self.l.mixed_in_from(s).unwrap_or(s);
        let owner = self.l.initial_owner(from).map(|o| self.l.u.binary_name(o)).unwrap_or_default();
        original_name(&self.l.u.symbol(s).name, &owner)
    }
}
