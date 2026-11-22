// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Names.scala
//   ir/shared/src/main/scala/org/scalajs/ir/WellKnownNames.scala

use std::sync::Arc;

use crate::Error;
use crate::ty::TypeRef;

/// Holds the encoded name of `java.lang.Object`.
pub const OBJECT_CLASS: &str = "java.lang.Object";
/// Holds the encoded name of `java.lang.Class`.
pub const CLASS_CLASS: &str = "java.lang.Class";
/// Holds the encoded name of `java.lang.Throwable`.
pub const THROWABLE_CLASS: &str = "java.lang.Throwable";
/// Holds the encoded name of `java.lang.String`, the hijacked class of strings.
pub const BOXED_STRING_CLASS: &str = "java.lang.String";

/// The encoded local name of the `this` binding.
const THIS_LOCAL_NAME: &str = ".this";
/// The simple names that may contain `<`.
const SPECIAL_METHOD_NAMES: [&str; 3] = ["<init>", "<stinit>", "<clinit>"];

/// Names a local variable or capture parameter, or `.this`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct LocalName(Arc<str>);

/// Names the label of a `Labeled` block.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct LabelName(Arc<str>);

/// Names a field without its class.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct SimpleFieldName(Arc<str>);

/// Names a method without its signature.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct SimpleMethodName(Arc<str>);

/// Names a class in full: `.`-separated simple names, such as `java.lang.Object`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ClassName(Arc<str>);

/// Names a field in full: its class and its simple name.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FieldName {
    pub class_name: ClassName,
    pub simple_name: SimpleFieldName,
}

/// Names a method in full: its simple name and its signature.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct MethodName {
    pub simple_name: SimpleMethodName,
    pub param_type_refs: Vec<TypeRef>,
    pub result_type_ref: TypeRef,
    pub is_reflective_proxy: bool,
}

fn invalid(name: &str) -> Error {
    Error::invalid(format!("invalid name `{name}`"))
}

/// Accepts a non-empty name without `/ . ; [`, and without `<` unless `angle_ok`.
fn check_simple(name: &str, angle_ok: bool) -> Result<(), Error> {
    let bad = |c: char| matches!(c, '.' | ';' | '[' | '/') || (c == '<' && !angle_ok);
    if name.is_empty() || name.contains(bad) { Err(invalid(name)) } else { Ok(()) }
}

impl LocalName {
    /// Validates a local name; `.this` is accepted as the `this` binding.
    pub fn new(name: impl Into<Arc<str>>) -> Result<Self, Error> {
        let name = name.into();
        if &*name != THIS_LOCAL_NAME {
            check_simple(&name, true)?;
        }
        Ok(LocalName(name))
    }

    /// Returns the name of the `this` binding.
    pub fn this() -> Self {
        LocalName(THIS_LOCAL_NAME.into())
    }

    /// Tells whether this is the `this` binding.
    pub fn is_this(&self) -> bool {
        &*self.0 == THIS_LOCAL_NAME
    }

    /// Returns the name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl LabelName {
    /// Validates a label name.
    pub fn new(name: impl Into<Arc<str>>) -> Result<Self, Error> {
        let name = name.into();
        check_simple(&name, true)?;
        Ok(LabelName(name))
    }

    /// Returns the name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl SimpleFieldName {
    /// Validates a simple field name.
    pub fn new(name: impl Into<Arc<str>>) -> Result<Self, Error> {
        let name = name.into();
        check_simple(&name, true)?;
        Ok(SimpleFieldName(name))
    }

    /// Returns the name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl SimpleMethodName {
    /// Validates a simple method name; only `<init>`, `<stinit>` and `<clinit>` may hold `<`.
    pub fn new(name: impl Into<Arc<str>>) -> Result<Self, Error> {
        let name = name.into();
        if !SPECIAL_METHOD_NAMES.contains(&&*name) {
            check_simple(&name, false)?;
        }
        Ok(SimpleMethodName(name))
    }

    /// Returns the name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Tells whether this is a constructor, static initializer or class initializer name.
    pub fn is_special(&self) -> bool {
        SPECIAL_METHOD_NAMES.contains(&&*self.0)
    }

    /// Tells whether this is the static initializer name `<stinit>`.
    pub fn is_static_initializer(&self) -> bool {
        &*self.0 == SPECIAL_METHOD_NAMES[1]
    }
}

impl ClassName {
    /// Validates a class name: non-empty simple names separated by `.`.
    pub fn new(name: impl Into<Arc<str>>) -> Result<Self, Error> {
        let name = name.into();
        for segment in name.split('.') {
            check_simple(segment, true).map_err(|_| invalid(&name))?;
        }
        Ok(ClassName(name))
    }

    /// Returns the name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FieldName {
    /// Creates the name of the field `simple_name` of `class_name`.
    pub fn new(class_name: ClassName, simple_name: SimpleFieldName) -> Self {
        FieldName { class_name, simple_name }
    }
}

impl MethodName {
    /// Creates a method name; a constructor or initializer must return `void`.
    pub fn new(
        simple_name: SimpleMethodName,
        param_type_refs: Vec<TypeRef>,
        result_type_ref: TypeRef,
    ) -> Result<Self, Error> {
        if simple_name.is_special() && result_type_ref != TypeRef::VOID {
            return Err(Error::invalid("a constructor or initializer must have a void result"));
        }
        Ok(MethodName { simple_name, param_type_refs, result_type_ref, is_reflective_proxy: false })
    }

    /// Creates the name of a reflective proxy, whose result is `java.lang.Object`.
    pub fn reflective_proxy(simple_name: SimpleMethodName, param_type_refs: Vec<TypeRef>) -> Self {
        let object = ClassName(OBJECT_CLASS.into());
        let result_type_ref = TypeRef::Class(object);
        MethodName { simple_name, param_type_refs, result_type_ref, is_reflective_proxy: true }
    }

    /// Encodes the name as Scala.js prints it, such as `println;Ljava.lang.Object;V`.
    pub fn display(&self) -> String {
        let mut out = self.simple_name.as_str().to_owned();
        for param in &self.param_type_refs {
            out.push(';');
            param.encode_into(&mut out);
        }
        out.push(';');
        if self.is_reflective_proxy {
            out.push('R');
        } else {
            self.result_type_ref.encode_into(&mut out);
        }
        out
    }

    /// Tells whether this is a constructor name, `<init>`.
    pub fn is_constructor(&self) -> bool {
        self.simple_name.as_str() == SPECIAL_METHOD_NAMES[0]
    }
}
