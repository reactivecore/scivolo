// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Serializer;
use crate::Error;
use crate::class_def::{
    AnyFieldDef, ClassDef, JsConstructorDef, JsMethodDef, JsMethodPropDef, JsNativeMemberDef, JsPropertyDef,
    MethodDef, TopLevelExportDef, TopLevelExportKind,
};
use crate::position::Position;
use crate::tags;
use crate::version::Version;

/// A member def as `writeMemberDef` sees it, in the order the class writes them.
enum Member<'a> {
    Field(&'a AnyFieldDef),
    Method(&'a MethodDef),
    JsConstructor(&'a JsConstructorDef),
    JsMethodProp(&'a JsMethodPropDef),
    JsNative(&'a JsNativeMemberDef),
}

impl Serializer {
    /// Writes the body of a class definition (`writeClassDef`).
    pub(super) fn class_def(&mut self, c: &ClassDef) -> Result<(), Error> {
        self.pos(&c.pos);
        self.class_ident(&c.name);
        self.original_name(&c.original_name);
        self.out.u8(c.kind as u8);
        self.out.bool(c.js_class_captures.is_some());
        if let Some(captures) = &c.js_class_captures {
            self.param_defs(captures);
        }
        self.out.bool(c.super_class.is_some());
        if let Some(s) = &c.super_class {
            self.class_ident(s);
        }
        self.out.count(c.interfaces.len());
        c.interfaces.iter().for_each(|i| self.class_ident(i));
        self.opt_tree(&c.js_super_class)?;
        self.js_native_load_spec(c.js_native_load_spec.as_ref());

        let members: Vec<Member> = (c.fields.iter().map(Member::Field))
            .chain(c.methods.iter().map(Member::Method))
            .chain(c.js_constructor.iter().map(Member::JsConstructor))
            .chain(c.js_method_props.iter().map(Member::JsMethodProp))
            .chain(c.js_native_members.iter().map(Member::JsNative))
            .collect();
        self.out.count(members.len());
        members.into_iter().try_for_each(|m| self.member_def(m))?;

        self.out.count(c.top_level_export_defs.len());
        c.top_level_export_defs.iter().try_for_each(|e| self.top_level_export_def(e))?;
        self.out.i32(c.optimizer_hints.0);
        Ok(())
    }

    fn member_def(&mut self, member: Member) -> Result<(), Error> {
        match member {
            Member::Field(AnyFieldDef::Field(f)) => {
                self.pos(&f.pos);
                self.out.u8(tags::FIELD_DEF);
                self.out.i32(f.flags.0);
                self.field_ident_for_enclosing_class(&f.name);
                self.original_name(&f.original_name);
                self.tpe(&f.ftpe);
            }
            Member::Field(AnyFieldDef::JsField(f)) => {
                self.pos(&f.pos);
                self.out.u8(tags::JS_FIELD_DEF);
                self.out.i32(f.flags.0);
                self.tree(&f.name)?;
                self.tpe(&f.ftpe);
            }
            Member::Method(m) => {
                self.sized(tags::METHOD_DEF, &m.pos, &m.version, |s| {
                    s.out.i32(m.flags.0);
                    s.method_ident(&m.name);
                    s.original_name(&m.original_name);
                    s.param_defs(&m.args);
                    s.tpe(&m.result_type);
                    s.opt_tree(&m.body)?;
                    s.out.i32(m.optimizer_hints.0);
                    Ok(())
                })?;
            }
            Member::JsConstructor(c) => {
                self.sized(tags::JS_CONSTRUCTOR_DEF, &c.pos, &c.version, |s| {
                    s.out.i32(c.flags.0);
                    s.param_defs(&c.args);
                    s.opt_param_def(&c.rest_param);
                    s.pos(&c.body.pos);
                    s.trees(&c.body.before_super)?;
                    s.tree(&c.body.super_call)?;
                    s.trees(&c.body.after_super)?;
                    s.out.i32(c.optimizer_hints.0);
                    Ok(())
                })?;
            }
            Member::JsMethodProp(JsMethodPropDef::Method(m)) => self.js_method_def(m)?,
            Member::JsMethodProp(JsMethodPropDef::Property(p)) => self.js_property_def(p)?,
            Member::JsNative(n) => {
                self.pos(&n.pos);
                self.out.u8(tags::JS_NATIVE_MEMBER_DEF);
                self.out.i32(n.flags.0);
                self.method_ident(&n.name);
                self.js_native_load_spec(Some(&n.js_native_load_spec));
            }
        }
        Ok(())
    }

    fn js_method_def(&mut self, m: &JsMethodDef) -> Result<(), Error> {
        self.sized(tags::JS_METHOD_DEF, &m.pos, &m.version, |s| {
            s.out.i32(m.flags.0);
            s.tree(&m.name)?;
            s.param_defs(&m.args);
            s.opt_param_def(&m.rest_param);
            s.tree(&m.body)?;
            s.out.i32(m.optimizer_hints.0);
            Ok(())
        })
    }

    fn js_property_def(&mut self, p: &JsPropertyDef) -> Result<(), Error> {
        self.sized(tags::JS_PROPERTY_DEF, &p.pos, &p.version, |s| {
            s.out.i32(p.flags.0);
            s.tree(&p.name)?;
            s.opt_tree(&p.getter_body)?;
            s.out.bool(p.setter_arg_and_body.is_some());
            if let Some((arg, body)) = &p.setter_arg_and_body {
                s.param_def(arg);
                s.tree(body)?;
            }
            Ok(())
        })
    }

    /// Writes a versioned member: position, tag, hash, then `body` after its byte length.
    fn sized(
        &mut self,
        tag: u8,
        pos: &Position,
        version: &Version,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.pos(pos);
        self.out.u8(tag);
        self.opt_hash(version);
        let start = self.out.bytes.len();
        self.out.i32(-1);
        body(self)?;
        let len = i32::try_from(self.out.bytes.len() - start)
            .map_err(|_| Error::invalid("member def larger than 2 GiB"))?;
        self.out.bytes[start..start + 4].copy_from_slice(&len.to_be_bytes());
        Ok(())
    }

    fn top_level_export_def(&mut self, e: &TopLevelExportDef) -> Result<(), Error> {
        self.pos(&e.pos);
        match &e.kind {
            TopLevelExportKind::JsClass { export_name } => {
                self.out.u8(tags::TOP_LEVEL_JS_CLASS_EXPORT_DEF);
                self.string(&e.module_id);
                self.string(export_name);
            }
            TopLevelExportKind::Module { export_name } => {
                self.out.u8(tags::TOP_LEVEL_MODULE_EXPORT_DEF);
                self.string(&e.module_id);
                self.string(export_name);
            }
            TopLevelExportKind::Method(m) => {
                self.out.u8(tags::TOP_LEVEL_METHOD_EXPORT_DEF);
                self.string(&e.module_id);
                self.js_method_def(m)?;
            }
            TopLevelExportKind::Field { export_name, field } => {
                self.out.u8(tags::TOP_LEVEL_FIELD_EXPORT_DEF);
                self.string(&e.module_id);
                self.string(export_name);
                self.field_ident_for_enclosing_class(field);
            }
        }
        Ok(())
    }
}
