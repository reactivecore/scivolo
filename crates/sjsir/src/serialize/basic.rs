// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Serializer;
use crate::class_def::{JsGlobalSpec, JsImportSpec, JsNativeLoadSpec};
use crate::names::MethodName;
use crate::position::{
    BYTE_COLUMNS, COLUMN_DIFF_BOUND, COLUMN_DIFF_SHIFT, LINE_DIFF_BOUND, LINE_DIFF_SHIFT, POS_FULL, POS_NONE,
    POS_SHORT_LINE, Position,
};
use crate::tags;
use crate::tree::{ClassIdent, FieldIdent, LocalIdent, MethodIdent, ParamDef};
use crate::ty::OriginalName;
use crate::utf16::Utf16String;
use crate::version::Version;

impl Serializer {
    /// Writes a position as a diff to the last one where it fits (`writePosition`).
    pub fn pos(&mut self, pos: &Position) {
        if pos.is_none() {
            return self.out.u8(POS_NONE);
        }
        let Some(last) = self.last_pos.as_ref().filter(|last| last.source == pos.source) else {
            self.full_pos(pos);
            return self.last_pos = Some(pos.clone());
        };
        let line_diff = pos.line.wrapping_sub(last.line);
        let column_diff = pos.column.wrapping_sub(last.column);
        let column_is_byte = (0..BYTE_COLUMNS).contains(&pos.column);
        if line_diff == 0 && (-COLUMN_DIFF_BOUND..COLUMN_DIFF_BOUND).contains(&column_diff) {
            self.out.u8((column_diff << COLUMN_DIFF_SHIFT) as u8);
        } else if (-LINE_DIFF_BOUND..LINE_DIFF_BOUND).contains(&line_diff) && column_is_byte {
            self.out.u8(((line_diff << LINE_DIFF_SHIFT) | 1) as u8);
            self.out.u8(pos.column as u8);
        } else if i16::try_from(line_diff).is_ok() && column_is_byte {
            self.out.u8(POS_SHORT_LINE);
            self.out.i16(line_diff as i16);
            self.out.u8(pos.column as u8);
        } else {
            self.full_pos(pos);
        }
        self.last_pos = Some(pos.clone());
    }

    fn full_pos(&mut self, pos: &Position) {
        self.out.u8(POS_FULL);
        let file = self.files.index_of(&*pos.source, || pos.source.clone());
        self.out.count(file);
        self.out.i32(pos.line);
        self.out.i32(pos.column);
    }

    /// Writes the index of a name in the name table.
    pub fn name(&mut self, name: &str) {
        let i = self.name_index(name);
        self.out.count(i);
    }

    /// Writes the index of a method name in the method name table.
    pub fn method_name(&mut self, name: &MethodName) {
        let i = self.method_name_index(name);
        self.out.count(i);
    }

    /// Writes the index of a string in the string table.
    pub fn string(&mut self, s: &Utf16String) {
        let i = self.strings.index_of(s, || s.clone());
        self.out.count(i);
    }

    /// Writes a count followed by the string indices.
    pub fn strings(&mut self, strings: &[Utf16String]) {
        self.out.count(strings.len());
        strings.iter().for_each(|s| self.string(s));
    }

    /// Writes a presence flag, then the name if present.
    pub fn original_name(&mut self, name: &OriginalName) {
        self.out.bool(name.is_some());
        if let Some(name) = name {
            self.name(name);
        }
    }

    /// Writes the position and the name of a local identifier.
    pub fn local_ident(&mut self, ident: &LocalIdent) {
        self.pos(&ident.pos);
        self.name(ident.name.as_str());
    }

    /// Writes the class name, the position and the simple name of a field identifier.
    pub fn field_ident(&mut self, ident: &FieldIdent) {
        self.name(ident.name.class_name.as_str());
        self.pos(&ident.pos);
        self.name(ident.name.simple_name.as_str());
    }

    /// Writes the position and the simple name of a field identifier of the enclosing class.
    pub fn field_ident_for_enclosing_class(&mut self, ident: &FieldIdent) {
        self.pos(&ident.pos);
        self.name(ident.name.simple_name.as_str());
    }

    /// Writes the position and the method name of a method identifier.
    pub fn method_ident(&mut self, ident: &MethodIdent) {
        self.pos(&ident.pos);
        self.method_name(&ident.name);
    }

    /// Writes the position and the name of a class identifier.
    pub fn class_ident(&mut self, ident: &ClassIdent) {
        self.pos(&ident.pos);
        self.name(ident.name.as_str());
    }

    /// Writes a parameter definition: position, name, original name, type and mutability.
    pub fn param_def(&mut self, param: &ParamDef) {
        self.pos(&param.pos);
        self.local_ident(&param.name);
        self.original_name(&param.original_name);
        self.tpe(&param.ptpe);
        self.out.bool(param.mutable);
    }

    /// Writes a count followed by the parameter definitions.
    pub fn param_defs(&mut self, params: &[ParamDef]) {
        self.out.count(params.len());
        params.iter().for_each(|p| self.param_def(p));
    }

    /// Writes a presence flag, then the parameter definition if present.
    pub fn opt_param_def(&mut self, param: &Option<ParamDef>) {
        self.out.bool(param.is_some());
        if let Some(p) = param {
            self.param_def(p);
        }
    }

    /// Writes the tag and the payload of a JS native load spec, or the none tag.
    pub fn js_native_load_spec(&mut self, spec: Option<&JsNativeLoadSpec>) {
        match spec {
            None => self.out.u8(tags::JS_NATIVE_LOAD_SPEC_NONE),
            Some(JsNativeLoadSpec::Global(g)) => {
                self.out.u8(tags::JS_NATIVE_LOAD_SPEC_GLOBAL);
                self.global_spec(g);
            }
            Some(JsNativeLoadSpec::Import(i)) => {
                self.out.u8(tags::JS_NATIVE_LOAD_SPEC_IMPORT);
                self.import_spec(i);
            }
            Some(JsNativeLoadSpec::ImportWithGlobalFallback(i, g)) => {
                self.out.u8(tags::JS_NATIVE_LOAD_SPEC_IMPORT_WITH_GLOBAL_FALLBACK);
                self.import_spec(i);
                self.global_spec(g);
            }
        }
    }

    fn global_spec(&mut self, g: &JsGlobalSpec) {
        self.string(&g.global_ref);
        self.strings(&g.path);
    }

    fn import_spec(&mut self, i: &JsImportSpec) {
        self.string(&i.module);
        self.strings(&i.path);
    }

    /// Writes a presence flag, then the hash if the version carries one.
    pub fn opt_hash(&mut self, version: &Version) {
        self.out.bool(version.is_hash());
        if let Version::Hash(hash) = version {
            self.out.raw(hash);
        }
    }
}
