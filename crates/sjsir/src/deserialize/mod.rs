// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

mod basic;
mod members;
mod tree;
mod ty;

use std::sync::Arc;

use crate::class_def::ClassDef;
use crate::data::DataIn;
use crate::names::{ClassName, MethodName, OBJECT_CLASS, SimpleMethodName};
use crate::position::Position;
use crate::ty::TypeRef;
use crate::utf16::Utf16String;
use crate::{Error, IR_MAGIC, IR_VERSION};

/// Deserializes the class definition of a `.sjsir` file of IR version 1.22, as Scala.js 1.22's
/// `Serializers.deserialize` reads it; bytes after the class definition are ignored.
///
/// Refuses files of any other IR version (Scala.js would migrate older ones), malformed
/// files, and names or trees that Scala.js's constructors reject.
pub fn deserialize(bytes: &[u8]) -> Result<ClassDef, Error> {
    let mut input = DataIn::new(bytes);
    if input.i32()? != IR_MAGIC {
        return Err(Error::NotScalaJsIr);
    }
    let version = String::from_utf16_lossy(&input.utf()?);
    if version != IR_VERSION {
        return Err(Error::UnsupportedVersion(version));
    }
    let mut reader = Deserializer {
        input,
        files: Vec::new(),
        names: Vec::new(),
        method_names: Vec::new(),
        strings: Vec::new(),
        last_pos: None,
        enclosing_class: None,
    };
    reader.tables()?;
    reader.class_def()
}

/// Reads a class definition after the header, with the file's tables.
struct Deserializer<'a> {
    input: DataIn<'a>,
    files: Vec<Arc<str>>,
    names: Vec<Arc<str>>,
    method_names: Vec<MethodName>,
    strings: Vec<Utf16String>,
    last_pos: Option<Position>,
    enclosing_class: Option<ClassName>,
}

impl Deserializer<'_> {
    /// Reads the entry points info (discarded) and the file, name, method name and string tables.
    fn tables(&mut self) -> Result<(), Error> {
        let len = self.input.count()?;
        self.input.take(len)?;
        self.input.bool()?;

        for _ in 0..self.input.count()? {
            let file = String::from_utf16(&self.input.utf()?)
                .map_err(|_| Error::invalid("source file URI with a lone surrogate"))?;
            self.files.push(file.into());
        }

        for _ in 0..self.input.count()? {
            let len = self.input.count()?;
            let name = std::str::from_utf8(self.input.take(len)?)
                .map_err(|_| Error::invalid("name is not valid UTF-8"))?;
            self.names.push(name.into());
        }

        for _ in 0..self.input.count()? {
            let simple = SimpleMethodName::new(self.name()?)?;
            let params = (0..self.input.count()?).map(|_| self.type_ref()).collect::<Result<Vec<_>, _>>()?;
            let result = self.type_ref()?;
            let name = if self.input.bool()? {
                let TypeRef::Class(c) = &result else {
                    return Err(Error::invalid("reflective proxy with a primitive result"));
                };
                if c.as_str() != OBJECT_CLASS {
                    return Err(Error::invalid("reflective proxy not returning java.lang.Object"));
                }
                MethodName::reflective_proxy(simple, params)
            } else {
                MethodName::new(simple, params, result)?
            };
            self.method_names.push(name);
        }

        for _ in 0..self.input.count()? {
            let units = self.input.utf()?;
            self.strings.push(Utf16String::from_units(units));
        }
        Ok(())
    }

    /// Reads a name index and returns the name.
    fn name(&mut self) -> Result<Arc<str>, Error> {
        let i = self.input.count()?;
        self.names.get(i).cloned().ok_or_else(|| Error::invalid(format!("name index {i}")))
    }
}
