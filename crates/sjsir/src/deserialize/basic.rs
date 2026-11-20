// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Deserializer;
use crate::Error;
use crate::class_def::{JsGlobalSpec, JsImportSpec, JsNativeLoadSpec};
use crate::names::{ClassName, FieldName, LabelName, LocalName, MethodName, SimpleFieldName};
use crate::position::Position;
use crate::tags;
use crate::tree::{ClassIdent, FieldIdent, LocalIdent, MethodIdent, ParamDef, SimpleFieldIdent};
use crate::ty::OriginalName;
use crate::utf16::Utf16String;
use crate::version::{HASH_LEN, Version};

/// First byte of an absent position.
const POS_NONE: i8 = -1;
/// Low four bits of the first byte of a full position.
const POS_FULL: i8 = 0x07;
/// Low four bits of the first byte of a position whose line diff takes 16 bits.
const POS_SHORT_LINE: i8 = 0x03;
/// Mask of the format bits of a full or 16-bit line diff position.
const POS_FORMAT_MASK: i8 = 0x0f;

impl Deserializer<'_> {
    /// Reads a position written as a diff to the last one (`readPosition`).
    pub(super) fn pos(&mut self) -> Result<Position, Error> {
        let first = self.input.i8()?;
        if first == POS_NONE {
            return Ok(Position::none());
        }
        let pos = if first & POS_FORMAT_MASK == POS_FULL {
            let i = self.input.count()?;
            let file = self.files.get(i).cloned();
            let file = file.ok_or_else(|| Error::invalid(format!("file index {i}")))?;
            Position::new(file, self.input.i32()?, self.input.i32()?)
        } else {
            let last = self.last_pos.as_ref();
            let last = last.ok_or_else(|| Error::invalid("first position is not full"))?;
            let (line, column) = if first & 1 == 0 {
                (last.line, last.column.wrapping_add(i32::from(first >> 1)))
            } else if first & 3 == 1 {
                (last.line.wrapping_add(i32::from(first >> 2)), i32::from(self.input.u8()?))
            } else if first & POS_FORMAT_MASK == POS_SHORT_LINE {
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

    pub(super) fn class_name(&mut self) -> Result<ClassName, Error> {
        ClassName::new(self.name()?)
    }

    pub(super) fn class_names(&mut self) -> Result<Vec<ClassName>, Error> {
        (0..self.input.count()?).map(|_| self.class_name()).collect()
    }

    pub(super) fn local_name(&mut self) -> Result<LocalName, Error> {
        LocalName::new(self.name()?)
    }

    pub(super) fn label_name(&mut self) -> Result<LabelName, Error> {
        LabelName::new(self.name()?)
    }

    pub(super) fn method_name(&mut self) -> Result<MethodName, Error> {
        let i = self.input.count()?;
        let name = self.method_names.get(i).cloned();
        name.ok_or_else(|| Error::invalid(format!("method name index {i}")))
    }

    pub(super) fn string(&mut self) -> Result<Utf16String, Error> {
        let i = self.input.count()?;
        self.strings.get(i).cloned().ok_or_else(|| Error::invalid(format!("string index {i}")))
    }

    pub(super) fn strings(&mut self) -> Result<Vec<Utf16String>, Error> {
        (0..self.input.count()?).map(|_| self.string()).collect()
    }

    pub(super) fn original_name(&mut self) -> Result<OriginalName, Error> {
        Ok(if self.input.bool()? { Some(self.name()?) } else { None })
    }

    pub(super) fn local_ident(&mut self) -> Result<LocalIdent, Error> {
        let pos = self.pos()?;
        Ok(LocalIdent { name: self.local_name()?, pos })
    }

    pub(super) fn simple_field_ident(&mut self) -> Result<SimpleFieldIdent, Error> {
        let pos = self.pos()?;
        Ok(SimpleFieldIdent { name: SimpleFieldName::new(self.name()?)?, pos })
    }

    pub(super) fn field_ident(&mut self) -> Result<FieldIdent, Error> {
        let class_name = self.class_name()?;
        let pos = self.pos()?;
        let simple_name = SimpleFieldName::new(self.name()?)?;
        Ok(FieldIdent { name: FieldName::new(class_name, simple_name), pos })
    }

    pub(super) fn field_ident_for_enclosing_class(&mut self) -> Result<FieldIdent, Error> {
        let pos = self.pos()?;
        let simple_name = SimpleFieldName::new(self.name()?)?;
        let class_name = self.enclosing_class.clone().expect("read inside a class def");
        Ok(FieldIdent { name: FieldName::new(class_name, simple_name), pos })
    }

    pub(super) fn method_ident(&mut self) -> Result<MethodIdent, Error> {
        let pos = self.pos()?;
        Ok(MethodIdent { name: self.method_name()?, pos })
    }

    pub(super) fn class_ident(&mut self) -> Result<ClassIdent, Error> {
        let pos = self.pos()?;
        Ok(ClassIdent { name: self.class_name()?, pos })
    }

    pub(super) fn class_idents(&mut self) -> Result<Vec<ClassIdent>, Error> {
        (0..self.input.count()?).map(|_| self.class_ident()).collect()
    }

    pub(super) fn param_def(&mut self) -> Result<ParamDef, Error> {
        let pos = self.pos()?;
        let name = self.local_ident()?;
        let original_name = self.original_name()?;
        let ptpe = self.tpe()?;
        Ok(ParamDef { name, original_name, ptpe, mutable: self.input.bool()?, pos })
    }

    pub(super) fn param_defs(&mut self) -> Result<Vec<ParamDef>, Error> {
        (0..self.input.count()?).map(|_| self.param_def()).collect()
    }

    pub(super) fn opt_param_def(&mut self) -> Result<Option<ParamDef>, Error> {
        if self.input.bool()? { self.param_def().map(Some) } else { Ok(None) }
    }

    pub(super) fn js_native_load_spec(&mut self) -> Result<Option<JsNativeLoadSpec>, Error> {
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

    pub(super) fn opt_hash(&mut self) -> Result<Version, Error> {
        if !self.input.bool()? {
            return Ok(Version::Unversioned);
        }
        let hash = self.input.take(HASH_LEN)?;
        Ok(Version::Hash(hash.try_into().expect("slice of HASH_LEN bytes")))
    }
}
