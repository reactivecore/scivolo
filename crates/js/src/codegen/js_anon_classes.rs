// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Instances of anonymous JS classes, their class inlined where they are created (dotty's
//! `genNewAnonJSClass`, `genPrivateFieldsSymbol`).

use super::js_anon_parts::{abstract_type, assign, define_property, member_definition, string};
use super::js_constructor::zero_of;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    AnyFieldDef, ClassDef, Closure, ClosureFlags, LocalIdent, LocalName, Position, Tree, TreeKind, Type,
    Utf16String,
};
use syntax::ast::Span;
use tasty::SymbolId;

/// The class of the Scala.js runtime's package object.
const RUNTIME_PACKAGE: &str = "scala.scalajs.runtime.package$";
/// The runtime method giving the key of the private fields of anonymous JS classes.
const PRIVATE_FIELDS_SYMBOL: &str = "privateFieldsSymbol";
/// The name of the local holding the instance of an anonymous JS class.
const THIS: &str = "this";

impl Gen<'_, '_> {
    /// Selects private field `f` of `qualifier`, an instance of an anonymous JS class, in its
    /// object of private fields (dotty's `genAssignableField` of an anonymous JS class).
    pub fn anon_private_field(&mut self, f: SymbolId, qualifier: Box<Tree>, pos: Position) -> Result<Tree> {
        let fields = Box::new(self.private_fields_symbol(&pos)?);
        let fields = Box::new(Tree::new(TreeKind::JsSelect { qualifier, item: fields }, pos.clone()));
        let name = self.field_ident(f, &pos)?.name.simple_name.as_str().to_owned();
        let item =
            Box::new(Tree::new(TreeKind::StringLiteral(Utf16String::from(name.as_str())), pos.clone()));
        Ok(Tree::new(TreeKind::JsSelect { qualifier: fields, item }, pos))
    }

    /// Calls `runtime.privateFieldsSymbol()` (dotty's `genPrivateFieldsSymbol`).
    fn private_fields_symbol(&mut self, pos: &Position) -> Result<Tree> {
        let runtime = self.l.u.class_of_binary_name(RUNTIME_PACKAGE).expect("the Scala.js runtime");
        let m = self.l.u.decls_named(runtime, PRIVATE_FIELDS_SYMBOL)[0];
        let receiver = self.load_module(runtime, pos.clone())?;
        self.apply_method(receiver, m, Vec::new(), pos)
    }

    /// Generates `new` of anonymous JS class `class` of super class value `super_value` with
    /// captured values `captures` at `pos` (dotty's `genNewAnonJSClass`): its methods in an
    /// abstract JS type, its instance built by an arrow function over its class captures running
    /// its constructor on an object of its fields, methods and properties.
    pub fn gen_new_anon_js_class(
        &mut self,
        class: SymbolId,
        (super_value, captures): (Tree, Vec<Tree>),
        pos: &Position,
    ) -> Result<Tree> {
        let Some(&td) = self.unit_classes.get(&class) else {
            return unsupported(Span::NONE, "an anonymous JS class of another unit on Scala.js");
        };
        let this = self.locals.fresh(Some(THIS));
        let def = self.gen_in_class_scope(class, td, &this)?;
        let self_ref = |pos: &Position| {
            let name = LocalName::new(this.clone()).expect("a local name");
            Tree::new(TreeKind::VarRef { name, tpe: Type::Any }, pos.clone())
        };
        let mut members = Vec::new();
        let (mut private, mut exposed) = (Vec::new(), Vec::new());
        for f in &def.fields {
            match f {
                AnyFieldDef::Field(f) => {
                    private.push((f.name.name.simple_name.as_str().to_owned(), f.ftpe.clone(), f.pos.clone()))
                }
                AnyFieldDef::JsField(f) => exposed.push(f.clone()),
            }
        }
        if !private.is_empty() {
            let values = private.iter().map(|(n, t, p)| (string(n, p), zero_of(t, p))).collect();
            let value = Tree::new(TreeKind::JsObjectConstr(values), pos.clone());
            let descriptor =
                Tree::new(TreeKind::JsObjectConstr(vec![(string("value", pos), value)]), pos.clone());
            let class_pos = self.pos_of(td);
            let key = self.private_fields_symbol(&class_pos)?;
            members.push(define_property(self_ref(pos), key, descriptor, pos));
        }
        for f in exposed {
            let target = Tree::new(
                TreeKind::JsSelect { qualifier: Box::new(self_ref(&f.pos)), item: Box::new(f.name) },
                f.pos.clone(),
            );
            members.push(assign(target, zero_of(&f.ftpe, &f.pos), &f.pos));
        }
        for p in def.js_method_props.clone() {
            members.push(member_definition(p, &self_ref));
        }

        let ctor = def.js_constructor.clone().expect("a JS constructor");
        let class_captures = def.js_class_captures.clone().expect("the class captures of a nested class");
        let body = ctor.body;
        let super_pos = body.super_call.pos.clone();
        let TreeKind::JsSuperConstructorCall(args) = body.super_call.kind else {
            unreachable!("a super call")
        };
        let object = def.super_class.as_ref().is_some_and(|s| s.name.as_str() == JS_OBJECT_CLASS);
        let instance = match args.is_empty() && object {
            true => Tree::new(TreeKind::JsObjectConstr(Vec::new()), super_pos.clone()),
            false => {
                let ctor = Box::new(Tree::new(
                    TreeKind::VarRef { name: class_captures[0].name.name.clone(), tpe: Type::Any },
                    super_pos.clone(),
                ));
                Tree::new(TreeKind::JsNew { ctor, args }, super_pos.clone())
            }
        };
        let name = LocalIdent { name: ir(LocalName::new(this.clone()))?, pos: super_pos.clone() };
        let self_def = TreeKind::VarDef {
            name,
            original_name: Some(THIS.into()),
            vtpe: Type::Any,
            mutable: false,
            rhs: Box::new(instance),
        };
        let mut stats = body.before_super;
        stats.push(Tree::new(self_def, super_pos));
        stats.extend(members);
        stats.extend(body.after_super);

        self.generated.push(abstract_type(def)?);
        let closure = Closure {
            flags: ClosureFlags::ARROW,
            capture_params: class_captures,
            params: Vec::new(),
            rest_param: None,
            result_type: Type::Any,
            body: Tree::block(stats.into_iter().chain(std::iter::once(self_ref(pos))).collect(), pos.clone()),
            capture_values: std::iter::once(super_value).chain(captures).collect(),
        };
        let fun = Box::new(Tree::new(TreeKind::Closure(Box::new(closure)), pos.clone()));
        Ok(Tree::new(TreeKind::JsFunctionApply { fun, args: Vec::new() }, pos.clone()))
    }

    /// Generates anonymous JS class `class` of definition `td` in a scope of its own, its
    /// constructor's `this` the local `this`.
    fn gen_in_class_scope(
        &mut self,
        class: SymbolId,
        td: typer::tpd::TNodeId,
        this: &str,
    ) -> Result<ClassDef> {
        let outer = (self.class.replace(class), std::mem::take(&mut self.delambdafy), self.method.take());
        let (outer_this, outer_value) = (self.this_local.take(), self.contextual_js_class.take());
        let outer_self = self.anon_self.replace(this.to_owned());
        let outer_file = self.file;
        let pos = self.pos_of(td);
        let def = self.gen_non_native_js_class(td, class, &pos);
        (self.class, self.delambdafy, self.method) = outer;
        (self.this_local, self.contextual_js_class) = (outer_this, outer_value);
        self.anon_self = outer_self;
        self.file = outer_file;
        def
    }
}

/// The class `js.Object`.
const JS_OBJECT_CLASS: &str = "scala.scalajs.js.Object";
