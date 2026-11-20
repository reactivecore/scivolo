// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Deserializer;
use crate::Error;
use crate::class_def::{
    AnyFieldDef, ClassDef, FieldDef, JsConstructorBody, JsConstructorDef, JsFieldDef, JsMethodDef,
    JsMethodPropDef, JsNativeMemberDef, JsPropertyDef, MethodDef, TopLevelExportDef, TopLevelExportKind,
};
use crate::flags::{ClassKind, MemberFlags, OptimizerHints};
use crate::position::Position;
use crate::tags;
use crate::tree::TreeKind;
use crate::version::Version;

impl Deserializer<'_> {
    /// Reads the class definition after the tables (`readClassDef`).
    pub(super) fn class_def(&mut self) -> Result<ClassDef, Error> {
        let pos = self.pos()?;
        let name = self.class_ident()?;
        self.enclosing_class = Some(name.name.clone());
        let original_name = self.original_name()?;
        let kind = ClassKind::from_byte(self.input.u8()?)?;
        let js_class_captures = if self.input.bool()? { Some(self.param_defs()?) } else { None };
        let super_class = if self.input.bool()? { Some(self.class_ident()?) } else { None };
        let interfaces = self.class_idents()?;
        let js_super_class = self.opt_tree()?;
        let js_native_load_spec = self.js_native_load_spec()?;

        let mut class = ClassDef {
            name,
            original_name,
            kind,
            js_class_captures,
            super_class,
            interfaces,
            js_super_class,
            js_native_load_spec,
            fields: Vec::new(),
            methods: Vec::new(),
            js_constructor: None,
            js_method_props: Vec::new(),
            js_native_members: Vec::new(),
            top_level_export_defs: Vec::new(),
            optimizer_hints: OptimizerHints::default(),
            pos,
        };
        for _ in 0..self.input.count()? {
            self.member_def(&mut class)?;
        }
        class.top_level_export_defs =
            (0..self.input.count()?).map(|_| self.top_level_export_def()).collect::<Result<_, _>>()?;
        class.optimizer_hints = OptimizerHints(self.input.i32()?);
        Ok(class)
    }

    /// Reads a member def and adds it to its list in `class`.
    fn member_def(&mut self, class: &mut ClassDef) -> Result<(), Error> {
        let pos = self.pos()?;
        match self.input.u8()? {
            tags::FIELD_DEF => {
                let flags = MemberFlags(self.input.i32()?);
                let name = self.field_ident_for_enclosing_class()?;
                let original_name = self.original_name()?;
                let ftpe = self.tpe()?;
                let f = FieldDef { flags, name, original_name, ftpe, pos };
                class.fields.push(AnyFieldDef::Field(f));
            }
            tags::JS_FIELD_DEF => {
                let flags = MemberFlags(self.input.i32()?);
                let f = JsFieldDef { flags, name: self.tree()?, ftpe: self.tpe()?, pos };
                class.fields.push(AnyFieldDef::JsField(f));
            }
            tags::METHOD_DEF => {
                let version = self.versioned()?;
                class.methods.push(MethodDef {
                    flags: MemberFlags(self.input.i32()?),
                    name: self.method_ident()?,
                    original_name: self.original_name()?,
                    args: self.param_defs()?,
                    result_type: self.tpe()?,
                    body: self.opt_tree()?,
                    optimizer_hints: OptimizerHints(self.input.i32()?),
                    version,
                    pos,
                });
            }
            tags::JS_CONSTRUCTOR_DEF => {
                let ctor = self.js_constructor_def(pos)?;
                if class.js_constructor.replace(ctor).is_some() {
                    return Err(Error::invalid("several JS constructors"));
                }
            }
            tags::JS_METHOD_DEF => {
                let m = self.js_method_def(pos)?;
                class.js_method_props.push(JsMethodPropDef::Method(m));
            }
            tags::JS_PROPERTY_DEF => {
                let version = self.versioned()?;
                let flags = MemberFlags(self.input.i32()?);
                let name = self.tree()?;
                let getter_body = self.opt_tree()?;
                let setter_arg_and_body =
                    if self.input.bool()? { Some((self.param_def()?, self.tree()?)) } else { None };
                let p = JsPropertyDef { flags, name, getter_body, setter_arg_and_body, version, pos };
                class.js_method_props.push(JsMethodPropDef::Property(p));
            }
            tags::JS_NATIVE_MEMBER_DEF => {
                let flags = MemberFlags(self.input.i32()?);
                let name = self.method_ident()?;
                let spec = self.js_native_load_spec()?;
                let spec = spec.ok_or_else(|| Error::invalid("native member without load spec"))?;
                let n = JsNativeMemberDef { flags, name, js_native_load_spec: spec, pos };
                class.js_native_members.push(n);
            }
            tag => return Err(Error::invalid(format!("member def tag {tag}"))),
        }
        Ok(())
    }

    /// Reads the hash and the byte length (discarded) of a versioned member.
    fn versioned(&mut self) -> Result<Version, Error> {
        let version = self.opt_hash()?;
        self.input.count()?;
        Ok(version)
    }

    fn js_constructor_def(&mut self, pos: Position) -> Result<JsConstructorDef, Error> {
        let version = self.versioned()?;
        let flags = MemberFlags(self.input.i32()?);
        let args = self.param_defs()?;
        let rest_param = self.opt_param_def()?;
        let body_pos = self.pos()?;
        let before_super = self.trees()?;
        let super_call = self.tree()?;
        if !matches!(super_call.kind, TreeKind::JsSuperConstructorCall(_)) {
            return Err(Error::invalid("JS constructor without a super constructor call"));
        }
        let after_super = self.trees()?;
        let body = JsConstructorBody { before_super, super_call, after_super, pos: body_pos };
        let optimizer_hints = OptimizerHints(self.input.i32()?);
        Ok(JsConstructorDef { flags, args, rest_param, body, optimizer_hints, version, pos })
    }

    fn js_method_def(&mut self, pos: Position) -> Result<JsMethodDef, Error> {
        Ok(JsMethodDef {
            version: self.versioned()?,
            flags: MemberFlags(self.input.i32()?),
            name: self.tree()?,
            args: self.param_defs()?,
            rest_param: self.opt_param_def()?,
            body: self.tree()?,
            optimizer_hints: OptimizerHints(self.input.i32()?),
            pos,
        })
    }

    fn top_level_export_def(&mut self) -> Result<TopLevelExportDef, Error> {
        let pos = self.pos()?;
        let tag = self.input.u8()?;
        let module_id = self.string()?;
        let kind = match tag {
            tags::TOP_LEVEL_JS_CLASS_EXPORT_DEF => {
                TopLevelExportKind::JsClass { export_name: self.string()? }
            }
            tags::TOP_LEVEL_MODULE_EXPORT_DEF => TopLevelExportKind::Module { export_name: self.string()? },
            tags::TOP_LEVEL_METHOD_EXPORT_DEF => {
                let method_pos = self.pos()?;
                if self.input.u8()? != tags::JS_METHOD_DEF {
                    return Err(Error::invalid("exported method is not a JS method def"));
                }
                TopLevelExportKind::Method(Box::new(self.js_method_def(method_pos)?))
            }
            tags::TOP_LEVEL_FIELD_EXPORT_DEF => TopLevelExportKind::Field {
                export_name: self.string()?,
                field: self.field_ident_for_enclosing_class()?,
            },
            _ => return Err(Error::invalid(format!("top-level export tag {tag}"))),
        };
        Ok(TopLevelExportDef { module_id, kind, pos })
    }
}
