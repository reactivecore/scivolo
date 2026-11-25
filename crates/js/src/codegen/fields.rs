// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The fields of a class and the static getters of its static fields (dotty's
//! `genClassFields`).

use super::encode::{NOTHING_CLASS, signature_type_ref};
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    AnyFieldDef, ClassName, FieldDef, JsFieldDef, MemberFlags, MemberNamespace, MethodDef, MethodIdent,
    MethodName, OptimizerHints, SimpleMethodName, Tree, TreeKind, Type, Version,
};
use tasty::SymbolId;
use tasty::tags::{MUTABLE, STATIC};
use typer::tpd::{TNodeId, Tree as T};

impl Gen<'_, '_> {
    /// Generates the fields of class definition `td`, but its objects and native JS vals, and the
    /// static getters of its static fields; a field of type `Nothing` holds a `Nothing$` instead,
    /// a field exported at the top level is static of type `any`, one exported as a static
    /// member is its companion JS class's.
    pub fn gen_fields(&mut self, td: TNodeId) -> Result<(Vec<AnyFieldDef>, Vec<MethodDef>)> {
        let template = self.l.tpd.class_template(td).expect("a class template");
        let (mut fields, mut getters) = (Vec::new(), Vec::new());
        for stat in self.l.tpd.items(template.body).to_vec() {
            let T::ValDef { .. } = self.l.tpd.tree(stat) else { continue };
            let Some(f) =
                self.l.tpd.sym(stat).filter(|&f| !self.l.u.is_module(f) && !self.is_native_field(f))
            else {
                continue;
            };
            if self.static_export_name(f).is_some() {
                continue;
            }
            let pos = self.pos_of(stat);
            let flags = self.l.u.symbol(f).flags;
            let exported = self.is_top_level_exported_field(f);
            let static_ = flags.has(STATIC) || exported;
            let namespace = if static_ { MemberNamespace::PublicStatic } else { MemberNamespace::Public };
            let member_flags =
                MemberFlags::default().with_mutable(static_ || flags.has(MUTABLE)).with_namespace(namespace);
            let erased = self.symbol_erasure(f);
            let js_class = self.class.is_some_and(|c| self.is_non_native_js_class(c));
            if js_class && let tasty::Erased::Value(..) = erased {
                return unsupported(
                    self.l.tpd.span(stat),
                    "a field of a value class in a non-native JS class",
                );
            }
            let ftpe = match self.ir_type(&erased)? {
                _ if exported => Type::Any,
                Type::Nothing => {
                    Type::Class { name: ir(ClassName::new(NOTHING_CLASS))?, nullable: true, exact: false }
                }
                t => t,
            };
            if js_class && self.is_js_exposed(f) {
                let name = self.field_js_name(f, &pos)?;
                fields.push(AnyFieldDef::JsField(JsFieldDef { flags: member_flags, name, ftpe, pos }));
                continue;
            }
            let name = self.field_ident(f, &pos)?;
            let original_name = self.original_name_of(f);
            fields.push(AnyFieldDef::Field(FieldDef { flags: member_flags, name, original_name, ftpe, pos }));
            if static_ && !exported {
                getters.push(self.static_getter(f, stat)?);
            }
        }
        Ok((fields, getters))
    }

    /// Generates the public static getter of static field `f` defined by `vd`.
    fn static_getter(&mut self, f: SymbolId, vd: TNodeId) -> Result<MethodDef> {
        let pos = self.pos_of(vd);
        let class = self.class.expect("a class");
        let class_name = self.class_name(class)?;
        let field = self.field_ident(f, &pos)?;
        let erased = self.symbol_erasure(f);
        let ftpe = self.ir_type(&erased)?;
        let body = Tree::block(
            vec![
                Tree::new(TreeKind::LoadModule(class_name), pos.clone()),
                Tree::new(TreeKind::SelectStatic { field, tpe: ftpe.clone() }, pos.clone()),
            ],
            pos.clone(),
        );
        let result = signature_type_ref(&self.symbol_erasure(f))?;
        let simple = ir(SimpleMethodName::new(self.encoded_name(f)))?;
        let name = MethodIdent { name: ir(MethodName::new(simple, Vec::new(), result))?, pos: pos.clone() };
        Ok(MethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::PublicStatic),
            name,
            original_name: self.original_name_of(f),
            args: Vec::new(),
            result_type: ftpe,
            body: Some(body),
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos,
        })
    }
}
