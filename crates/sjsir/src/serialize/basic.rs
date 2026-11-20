// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Serializer;
use crate::class_def::{JsGlobalSpec, JsImportSpec, JsNativeLoadSpec};
use crate::names::MethodName;
use crate::position::Position;
use crate::tags;
use crate::tree::{ClassIdent, FieldIdent, LocalIdent, MethodIdent, ParamDef};
use crate::ty::OriginalName;
use crate::utf16::Utf16String;
use crate::version::Version;

/// First byte of a position as a full file, line and column.
pub const POS_FULL: u8 = 0x07;
/// First byte of an absent position.
pub const POS_NONE: u8 = 0xff;
/// First byte of a position whose line diff takes 16 bits.
pub const POS_SHORT_LINE: u8 = 0x03;

impl Serializer {
    /// Writes a position as a diff to the last one where it fits (`writePosition`).
    pub(super) fn pos(&mut self, pos: &Position) {
        if pos.is_none() {
            return self.out.u8(POS_NONE);
        }
        let Some(last) = self.last_pos.as_ref().filter(|last| last.source == pos.source) else {
            self.full_pos(pos);
            return self.last_pos = Some(pos.clone());
        };
        let line_diff = pos.line.wrapping_sub(last.line);
        let column_diff = pos.column.wrapping_sub(last.column);
        let column_is_byte = (0..256).contains(&pos.column);
        if line_diff == 0 && (-64..64).contains(&column_diff) {
            self.out.u8((column_diff << 1) as u8);
        } else if (-32..32).contains(&line_diff) && column_is_byte {
            self.out.u8(((line_diff << 2) | 1) as u8);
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

    pub(super) fn name(&mut self, name: &str) {
        let i = self.name_index(name);
        self.out.count(i);
    }

    pub(super) fn method_name(&mut self, name: &MethodName) {
        let i = self.method_name_index(name);
        self.out.count(i);
    }

    pub(super) fn string(&mut self, s: &Utf16String) {
        let i = self.strings.index_of(s, || s.clone());
        self.out.count(i);
    }

    pub(super) fn strings(&mut self, strings: &[Utf16String]) {
        self.out.count(strings.len());
        strings.iter().for_each(|s| self.string(s));
    }

    pub(super) fn original_name(&mut self, name: &OriginalName) {
        self.out.bool(name.is_some());
        if let Some(name) = name {
            self.name(name);
        }
    }

    pub(super) fn local_ident(&mut self, ident: &LocalIdent) {
        self.pos(&ident.pos);
        self.name(ident.name.as_str());
    }

    pub(super) fn field_ident(&mut self, ident: &FieldIdent) {
        self.name(ident.name.class_name.as_str());
        self.pos(&ident.pos);
        self.name(ident.name.simple_name.as_str());
    }

    pub(super) fn field_ident_for_enclosing_class(&mut self, ident: &FieldIdent) {
        self.pos(&ident.pos);
        self.name(ident.name.simple_name.as_str());
    }

    pub(super) fn method_ident(&mut self, ident: &MethodIdent) {
        self.pos(&ident.pos);
        self.method_name(&ident.name);
    }

    pub(super) fn class_ident(&mut self, ident: &ClassIdent) {
        self.pos(&ident.pos);
        self.name(ident.name.as_str());
    }

    pub(super) fn param_def(&mut self, param: &ParamDef) {
        self.pos(&param.pos);
        self.local_ident(&param.name);
        self.original_name(&param.original_name);
        self.tpe(&param.ptpe);
        self.out.bool(param.mutable);
    }

    pub(super) fn param_defs(&mut self, params: &[ParamDef]) {
        self.out.count(params.len());
        params.iter().for_each(|p| self.param_def(p));
    }

    pub(super) fn opt_param_def(&mut self, param: &Option<ParamDef>) {
        self.out.bool(param.is_some());
        if let Some(p) = param {
            self.param_def(p);
        }
    }

    pub(super) fn js_native_load_spec(&mut self, spec: Option<&JsNativeLoadSpec>) {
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

    pub(super) fn opt_hash(&mut self, version: &Version) {
        self.out.bool(version.is_hash());
        if let Version::Hash(hash) = version {
            self.out.raw(hash);
        }
    }
}
