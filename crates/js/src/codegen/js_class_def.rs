// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The definitions of non-native JS classes and objects (dotty's `genNonNativeJSClass`).

use super::delambdafy::THIS;
use super::js_names::JsName;
use super::js_types::JS_NAME_ANNOT;
use super::{Gen, ir};
use lower::Result;
use names::{name_kinds, nme};
use sjsir::{
    ClassDef, ClassKind, LocalIdent, LocalName, OptimizerHints, ParamDef, Position, Tree, TreeKind, Type,
};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::{PROTECTED, SYNTHETIC};
use typer::tpd::TNodeId;

/// The trait of `selectDynamic` and its kin, which the definition of a JS class does not list.
const SCALA_DYNAMIC: &str = "scala.Dynamic";
/// The class capture of a nested JS class holding its super class (dotty's
/// `JSSuperClassParamName`).
pub const SUPER_CLASS_PARAM: &str = "superClass$";

/// Builds the class capture `name` of the super class at `pos`.
fn super_class_param(name: LocalName, pos: &Position) -> ParamDef {
    let name = LocalIdent { name, pos: pos.clone() };
    ParamDef { name, original_name: None, ptpe: Type::Any, mutable: false, pos: pos.clone() }
}

impl Gen<'_, '_> {
    /// Tells whether `c` is a class or object extending `js.Any` without `@js.native` (dotty's
    /// `isNonNativeJSClass`).
    pub fn is_non_native_js_class(&mut self, c: SymbolId) -> bool {
        self.l.u.is_class(c) && !self.l.u.is_trait(c) && self.is_js_type(c) && !self.is_native_js(c)
    }

    /// Tells whether term `s` is a member JS sees of a non-native JS class (dotty's
    /// `isJSExposed` of `markExposedIfRequired`): neither private, also made public by
    /// `ExpandPrivate`, synthetic, a constructor nor a default getter; a field as its getter.
    pub fn is_js_exposed(&mut self, s: SymbolId) -> bool {
        let sym = self.l.u.symbol(s);
        let Some(owner) = sym.owner.filter(|_| sym.kind.is_term()) else { return false };
        let getter = self.l.field_getter(s).filter(|&g| self.l.u.symbol(g).name == sym.name);
        let s = getter.unwrap_or(s);
        if self.l.js_class_fields.contains_key(&s) {
            return true;
        }
        let qualified = self.l.u.access_qualifier(s).is_some();
        let sym = self.l.u.symbol(s);
        let expanded = self.l.unexpanded_name(s).is_some();
        let private = sym.is_private() || expanded || (qualified && !sym.flags.has(PROTECTED));
        let default_getter = sym.name.contains(name_kinds::DEFAULT_GETTER);
        let synthetic = sym.flags.has(SYNTHETIC);
        self.is_non_native_js_class(owner)
            && !synthetic
            && !private
            && !self.l.u.is_constructor(s)
            && !default_getter
            && !self.l.is_bridge(s)
            && !self.l.is_outer_accessor(s)
    }

    /// Tells whether class `c` is a nested JS class, an inner or a local one (dotty's
    /// `isNestedJSClass`), also once lambda lifting moved a local one.
    pub fn is_nested_js_class(&mut self, c: SymbolId) -> bool {
        let owner = self.l.u.symbol(c).owner.expect("a class's owner");
        let local = self.l.u.owner_before_lifting(c).is_some_and(|o| self.l.u.symbol(o).kind.is_term());
        self.is_js_type(c) && (local || !self.l.u.is_static_owner(owner))
    }

    /// Tells whether constructor parameter `p` of a JS class is a class capture: the outer
    /// instance or a captured value (dotty's `JSParamInfo.capture`).
    pub fn is_capture_param(&self, p: SymbolId) -> bool {
        self.l.u.symbol(p).name == nme::OUTER || self.l.is_captured_param(p)
    }

    /// Builds the explicit `this` parameter at `pos` of a method of a non-native JS class, which
    /// `this` stands for in its body (dotty's `genMethodDef`).
    pub fn js_this_param(&mut self, pos: &Position) -> Result<ParamDef> {
        let this = self.locals.fresh(Some(THIS));
        let name = LocalIdent { name: ir(LocalName::new(this.clone()))?, pos: pos.clone() };
        self.this_local = Some(this);
        Ok(ParamDef {
            name,
            original_name: Some(THIS.into()),
            ptpe: Type::Any,
            mutable: false,
            pos: pos.clone(),
        })
    }

    /// Selects field `f` of `qualifier`, an instance of a non-native JS class (dotty's
    /// `genAssignableField`): by its JS name if exposed, else privately, of an anonymous class
    /// in its object of private fields.
    pub fn js_class_field(&mut self, f: SymbolId, qualifier: Tree, pos: Position) -> Result<Tree> {
        let qualifier = Box::new(qualifier);
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        if !self.is_js_exposed(f) && self.l.is_anonymous_class(owner) {
            return self.anon_private_field(f, qualifier, pos);
        }
        if !self.is_js_exposed(f) {
            let field = self.field_ident(f, &pos)?;
            return Ok(Tree::new(TreeKind::JsPrivateSelect { qualifier, field }, pos));
        }
        let item = Box::new(self.field_js_name(f, &pos)?);
        Ok(Tree::new(TreeKind::JsSelect { qualifier, item }, pos))
    }

    /// Builds the JS name of exposed field `f`, its getter's.
    pub fn field_js_name(&mut self, f: SymbolId, pos: &Position) -> Result<Tree> {
        let name = self.field_js_name_of(f)?;
        self.js_name_tree(&name, pos)
    }

    /// Determines the JS name of exposed field `f`, its getter's.
    pub fn field_js_name_of(&mut self, f: SymbolId) -> Result<JsName> {
        let getter = self.l.field_getter(f).unwrap_or(f);
        Ok(match self.l.u.is_annotated(getter, JS_NAME_ANNOT) {
            _ if self.l.js_class_fields.contains_key(&getter) => self.js_name(getter, Span::NONE)?,
            true => self.js_name(getter, Span::NONE)?,
            false => JsName::Literal(self.l.u.symbol(getter).name.clone()),
        })
    }

    /// Generates non-native JS class or object `sym` of definition `td` (dotty's
    /// `genNonNativeJSClass`): its methods with an explicit `this`, its JS constructor merging
    /// the constructor's statements around the super constructor call, its fields, and a
    /// dispatcher for each JS name of an exposed method; of a nested class, its super class and
    /// outer instance or captured values as class captures. Refuses a nested object.
    pub fn gen_non_native_js_class(
        &mut self,
        td: TNodeId,
        sym: SymbolId,
        pos: &Position,
    ) -> Result<ClassDef> {
        let nested = self.is_nested_js_class(sym);
        let members = self.gen_js_class_members(td)?;
        let template = self.l.tpd.class_template(td).expect("a class template");
        let super_param = nested.then_some(SUPER_CLASS_PARAM);
        let ctors = (template.constr, members.constructors.as_slice());
        let (constructor, captures) = self.gen_js_constructor(ctors, super_param, pos)?;
        let js_class_captures = super_param.map(|name| {
            let name = LocalName::new(name).expect("a local name");
            std::iter::once(super_class_param(name, pos)).chain(captures).collect::<Vec<_>>()
        });
        let js_super_class = js_class_captures.as_ref().map(|c| {
            Tree::new(TreeKind::VarRef { name: c[0].name.name.clone(), tpe: Type::Any }, pos.clone())
        });
        let statics = self.gen_static_exports(sym, pos)?;
        let (mut fields, _) = self.gen_fields(td)?;
        fields.extend(statics.fields);
        let mut methods = members.methods;
        methods.extend(statics.initializer);
        let mut js_method_props = self.gen_js_class_dispatchers(members.exposed, &members.exposed_fields)?;
        js_method_props.extend(statics.method_props);
        let mut interfaces = self.interfaces(sym, pos)?;
        interfaces.retain(|i| i.name.as_str() != SCALA_DYNAMIC);
        let superclass = self.superclass(sym);
        let top_level_export_defs = self.gen_top_level_exports((sym, td), &Vec::new())?;
        Ok(ClassDef {
            name: self.class_ident(sym, pos)?,
            original_name: self.original_class_name(sym),
            kind: match self.l.u.is_static_module(sym) {
                true => ClassKind::JsModuleClass,
                false => ClassKind::JsClass,
            },
            js_class_captures,
            super_class: Some(self.class_ident(superclass, pos)?),
            interfaces,
            js_super_class,
            js_native_load_spec: None,
            fields,
            methods,
            js_constructor: Some(constructor),
            js_method_props,
            js_native_members: Vec::new(),
            top_level_export_defs,
            optimizer_hints: OptimizerHints::default(),
            pos: pos.clone(),
        })
    }
}
