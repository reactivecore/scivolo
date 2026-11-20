// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Deserializer;
use crate::Error;
use crate::class_def::{JsGlobalSpec, JsImportSpec, JsNativeLoadSpec};
use crate::names::{ClassName, FieldName, LabelName, LocalName, MethodName, SimpleFieldName};
use crate::position::{
    COLUMN_DIFF_SHIFT, LINE_DIFF_SHIFT, POS_FORMAT_MASK, POS_FULL, POS_NONE, POS_SHORT_LINE, Position,
};
use crate::tags;
use crate::tree::{ClassIdent, FieldIdent, LocalIdent, MethodIdent, ParamDef, SimpleFieldIdent};
use crate::ty::OriginalName;
use crate::utf16::Utf16String;
use crate::version::{HASH_LEN, Version};

impl Deserializer<'_> {
    /// Reads a position written as a diff to the last one (`readPosition`).
    pub fn pos(&mut self) -> Result<Position, Error> {
        let first = self.input.i8()?;
        let format = first as u8;
        if format == POS_NONE {
            return Ok(Position::none());
        }
        let line_diff_mask = (1 << LINE_DIFF_SHIFT) - 1;
        let pos = if format & POS_FORMAT_MASK == POS_FULL {
            let i = self.input.count()?;
            let file = self.files.get(i).cloned();
            let file = file.ok_or_else(|| Error::invalid(format!("file index {i}")))?;
            Position::new(file, self.input.i32()?, self.input.i32()?)
        } else {
            let last = self.last_pos.as_ref();
            let last = last.ok_or_else(|| Error::invalid("first position is not full"))?;
            let (line, column) = if format & 1 == 0 {
                (last.line, last.column.wrapping_add(i32::from(first >> COLUMN_DIFF_SHIFT)))
            } else if format & line_diff_mask == 1 {
                (last.line.wrapping_add(i32::from(first >> LINE_DIFF_SHIFT)), i32::from(self.input.u8()?))
            } else if format & POS_FORMAT_MASK == POS_SHORT_LINE {
                let line_diff = i32::from(self.input.i16()?);
                (last.line.wrapping_add(line_diff), i32::from(self.input.u8()?))
            } else {
                return Err(Error::invalid(format!("position format byte {first}")));
            };
            Position::new(last.source.clone(), line, column)
        };
        self.last_pos = Some(pos.clone());
        Ok(pos)
    }

    /// Reads a class name from the name table.
    pub fn class_name(&mut self) -> Result<ClassName, Error> {
        ClassName::new(self.name()?)
    }

    /// Reads a count followed by that many class names.
    pub fn class_names(&mut self) -> Result<Vec<ClassName>, Error> {
        (0..self.input.count()?).map(|_| self.class_name()).collect()
    }

    /// Reads a local name from the name table.
    pub fn local_name(&mut self) -> Result<LocalName, Error> {
        LocalName::new(self.name()?)
    }

    /// Reads a label name from the name table.
    pub fn label_name(&mut self) -> Result<LabelName, Error> {
        LabelName::new(self.name()?)
    }

    /// Reads a method name from the method name table.
    pub fn method_name(&mut self) -> Result<MethodName, Error> {
        let i = self.input.count()?;
        let name = self.method_names.get(i).cloned();
        name.ok_or_else(|| Error::invalid(format!("method name index {i}")))
    }

    /// Reads a string from the string table.
    pub fn string(&mut self) -> Result<Utf16String, Error> {
        let i = self.input.count()?;
        self.strings.get(i).cloned().ok_or_else(|| Error::invalid(format!("string index {i}")))
    }

    /// Reads a count followed by that many strings.
    pub fn strings(&mut self) -> Result<Vec<Utf16String>, Error> {
        (0..self.input.count()?).map(|_| self.string()).collect()
    }

    /// Reads a presence flag, then the name if present.
    pub fn original_name(&mut self) -> Result<OriginalName, Error> {
        Ok(if self.input.bool()? { Some(self.name()?) } else { None })
    }

    /// Reads the position and the name of a local identifier.
    pub fn local_ident(&mut self) -> Result<LocalIdent, Error> {
        let pos = self.pos()?;
        Ok(LocalIdent { name: self.local_name()?, pos })
    }

    /// Reads the position and the simple name of a field identifier.
    pub fn simple_field_ident(&mut self) -> Result<SimpleFieldIdent, Error> {
        let pos = self.pos()?;
        Ok(SimpleFieldIdent { name: SimpleFieldName::new(self.name()?)?, pos })
    }

    /// Reads the class name, the position and the simple name of a field identifier.
    pub fn field_ident(&mut self) -> Result<FieldIdent, Error> {
        let class_name = self.class_name()?;
        let pos = self.pos()?;
        let simple_name = SimpleFieldName::new(self.name()?)?;
        Ok(FieldIdent { name: FieldName::new(class_name, simple_name), pos })
    }

    /// Reads the position and the simple name of a field identifier of the enclosing class.
    pub fn field_ident_for_enclosing_class(&mut self) -> Result<FieldIdent, Error> {
        let pos = self.pos()?;
        let simple_name = SimpleFieldName::new(self.name()?)?;
        let class_name = self.enclosing_class.clone().expect("read inside a class def");
        Ok(FieldIdent { name: FieldName::new(class_name, simple_name), pos })
    }

    /// Reads the position and the method name of a method identifier.
    pub fn method_ident(&mut self) -> Result<MethodIdent, Error> {
        let pos = self.pos()?;
        Ok(MethodIdent { name: self.method_name()?, pos })
    }

    /// Reads the position and the name of a class identifier.
    pub fn class_ident(&mut self) -> Result<ClassIdent, Error> {
        let pos = self.pos()?;
        Ok(ClassIdent { name: self.class_name()?, pos })
    }

    /// Reads a count followed by that many class identifiers.
    pub fn class_idents(&mut self) -> Result<Vec<ClassIdent>, Error> {
        (0..self.input.count()?).map(|_| self.class_ident()).collect()
    }

    /// Reads a parameter definition: position, name, original name, type and mutability.
    pub fn param_def(&mut self) -> Result<ParamDef, Error> {
        let pos = self.pos()?;
        let name = self.local_ident()?;
        let original_name = self.original_name()?;
        let ptpe = self.tpe()?;
        Ok(ParamDef { name, original_name, ptpe, mutable: self.input.bool()?, pos })
    }

    /// Reads a count followed by that many parameter definitions.
    pub fn param_defs(&mut self) -> Result<Vec<ParamDef>, Error> {
        (0..self.input.count()?).map(|_| self.param_def()).collect()
    }

    /// Reads a presence flag, then the parameter definition if present.
    pub fn opt_param_def(&mut self) -> Result<Option<ParamDef>, Error> {
        if self.input.bool()? { self.param_def().map(Some) } else { Ok(None) }
    }

    /// Reads a JS native load spec, or `None` for the none tag; refuses unknown tags.
    pub fn js_native_load_spec(&mut self) -> Result<Option<JsNativeLoadSpec>, Error> {
        Ok(Some(match self.input.u8()? {
            tags::JS_NATIVE_LOAD_SPEC_NONE => return Ok(None),
            tags::JS_NATIVE_LOAD_SPEC_GLOBAL => JsNativeLoadSpec::Global(self.global_spec()?),
            tags::JS_NATIVE_LOAD_SPEC_IMPORT => JsNativeLoadSpec::Import(self.import_spec()?),
            tags::JS_NATIVE_LOAD_SPEC_IMPORT_WITH_GLOBAL_FALLBACK => {
                JsNativeLoadSpec::ImportWithGlobalFallback(self.import_spec()?, self.global_spec()?)
            }
            tag => return Err(Error::invalid(format!("JS native load spec tag {tag}"))),
        }))
    }

    fn global_spec(&mut self) -> Result<JsGlobalSpec, Error> {
        Ok(JsGlobalSpec { global_ref: self.string()?, path: self.strings()? })
    }

    fn import_spec(&mut self) -> Result<JsImportSpec, Error> {
        Ok(JsImportSpec { module: self.string()?, path: self.strings()? })
    }

    /// Reads a presence flag, then the hash if present; absent means unversioned.
    pub fn opt_hash(&mut self) -> Result<Version, Error> {
        if !self.input.bool()? {
            return Ok(Version::Unversioned);
        }
        let hash = self.input.take(HASH_LEN)?;
        Ok(Version::Hash(hash.try_into().expect("slice of HASH_LEN bytes")))
    }
}
