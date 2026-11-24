// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The definitions of non-native JS classes and objects (dotty's `genNonNativeJSClass`).

use super::delambdafy::THIS;
use super::js_types::{Convention, JS_NAME_ANNOT};
use super::{Gen, ir, unsupported};
use lower::Result;
use names::name_kinds;
use sjsir::{
    ClassDef, ClassKind, LocalIdent, LocalName, OptimizerHints, ParamDef, Position, Tree, TreeKind, Type,
    Utf16String,
};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::{FIELDaccessor, LAZY, PROTECTED, SYNTHETIC};
use typer::tpd::{TNodeId, Tree as T};

/// The trait of `selectDynamic` and its kin, which the definition of a JS class does not list.
const SCALA_DYNAMIC: &str = "scala.Dynamic";

impl Gen<'_, '_> {
    /// Tells whether `c` is a class or object extending `js.Any` without `@js.native` (dotty's
    /// `isNonNativeJSClass`).
    pub fn is_non_native_js_class(&mut self, c: SymbolId) -> bool {
        self.l.u.is_class(c) && !self.l.u.is_trait(c) && self.is_js_type(c) && !self.is_native_js(c)
    }

    /// Tells whether term `s` is a member JS sees of a non-native JS class (dotty's
    /// `isJSExposed` of `markExposedIfRequired`): neither private, synthetic, a constructor nor a
    /// default getter; a field as its getter.
    pub fn is_js_exposed(&mut self, s: SymbolId) -> bool {
        let sym = self.l.u.symbol(s);
        let Some(owner) = sym.owner.filter(|_| sym.kind.is_term()) else { return false };
        let getter = self.l.field_getter(s).filter(|&g| self.l.u.symbol(g).name == sym.name);
        let s = getter.unwrap_or(s);
        let qualified = self.l.u.access_qualifier(s).is_some();
        let sym = self.l.u.symbol(s);
        let private = sym.is_private() || (qualified && !sym.flags.has(PROTECTED));
        let default_getter = sym.name.contains(name_kinds::DEFAULT_GETTER);
        let synthetic = sym.flags.has(SYNTHETIC);
        self.is_non_native_js_class(owner)
            && !synthetic
            && !private
            && !self.l.u.is_constructor(s)
            && !default_getter
            && !self.l.is_bridge(s)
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
    /// `genAssignableField`): by its JS name if exposed, else privately.
    pub fn js_class_field(&mut self, f: SymbolId, qualifier: Tree, pos: Position) -> Result<Tree> {
        let qualifier = Box::new(qualifier);
        if !self.is_js_exposed(f) {
            let field = self.field_ident(f, &pos)?;
            return Ok(Tree::new(TreeKind::JsPrivateSelect { qualifier, field }, pos));
        }
        let item = Box::new(self.field_js_name(f, &pos)?);
        Ok(Tree::new(TreeKind::JsSelect { qualifier, item }, pos))
    }

    /// Builds the JS name of exposed field `f`, its getter's.
    pub fn field_js_name(&mut self, f: SymbolId, pos: &Position) -> Result<Tree> {
        let getter = self.l.field_getter(f).unwrap_or(f);
        let name = match self.l.u.is_annotated(getter, JS_NAME_ANNOT) {
            true => self.js_name(getter, Span::NONE)?,
            false => self.l.u.symbol(getter).name.clone(),
        };
        Ok(Tree::new(TreeKind::StringLiteral(Utf16String::from(name.as_str())), pos.clone()))
    }

    /// Generates non-native JS class or object `sym` of definition `td` (dotty's
    /// `genNonNativeJSClass`): its methods with an explicit `this`, its JS constructor merging
    /// the constructor's statements around the super constructor call, its fields, and a
    /// dispatcher for each JS name of an exposed method. Refuses a nested class.
    pub fn gen_non_native_js_class(
        &mut self,
        td: TNodeId,
        sym: SymbolId,
        pos: &Position,
    ) -> Result<ClassDef> {
        let span = self.l.tpd.span(td);
        let owner = self.l.u.symbol(sym).owner.expect("a class's owner");
        if !self.l.u.is_static_owner(owner) {
            return unsupported(span, "a nested or local non-native JS class on Scala.js");
        }
        let template = self.l.tpd.class_template(td).expect("a class template");
        let mut methods = Vec::new();
        let mut dispatch = Vec::new();
        let mut defs = Vec::new();
        for stat in self.l.tpd.items(template.body).to_vec() {
            let T::DefDef { rhs, .. } = *self.l.tpd.tree(stat) else { continue };
            let m = self.l.tpd.sym(stat).expect("a method's symbol");
            match self.is_delambdafy_target(m) {
                true => _ = self.delambdafy.insert(m, stat),
                false => defs.push((stat, m, rhs)),
            }
        }
        for (stat, m, rhs) in defs {
            let exposed = self.is_js_exposed(m);
            let accessor = self.l.u.symbol(m).flags.has(FIELDaccessor);
            if self.l.u.is_constructor(m) {
                let at = self.l.tpd.span(stat);
                return unsupported(at, "a secondary constructor of a non-native JS class on Scala.js");
            }
            self.check_js_class_member(m, stat, rhs.is_some())?;
            let lazy = self.l.u.symbol(m).flags.has(LAZY);
            if exposed && accessor && !lazy || rhs.is_none() || self.is_ignorable_default_param(stat) {
                continue;
            }
            methods.extend(self.gen_method(stat)?);
            if exposed {
                let field = self.l.lazy_field(m);
                let items = self.l.tpd.items(template.body);
                let field_def =
                    items.iter().copied().find(|&s| field.is_some() && self.l.tpd.sym(s) == field);
                dispatch.push((m, field_def.unwrap_or(stat)));
            }
        }
        let constructor = self.gen_js_constructor(template.constr, pos)?;
        let (fields, _) = self.gen_fields(td)?;
        let js_method_props = self.gen_js_class_dispatchers(dispatch)?;
        let mut interfaces = Vec::new();
        for i in self.interfaces(sym, pos)? {
            if i.name.as_str() != SCALA_DYNAMIC {
                interfaces.push(i);
            }
        }
        let superclass = self.superclass(sym);
        Ok(ClassDef {
            name: self.class_ident(sym, pos)?,
            original_name: self.original_class_name(sym),
            kind: match self.l.u.is_static_module(sym) {
                true => ClassKind::JsModuleClass,
                false => ClassKind::JsClass,
            },
            js_class_captures: None,
            super_class: Some(self.class_ident(superclass, pos)?),
            interfaces,
            js_super_class: None,
            js_native_load_spec: None,
            fields,
            methods,
            js_constructor: Some(constructor),
            js_method_props,
            js_native_members: Vec::new(),
            top_level_export_defs: Vec::new(),
            optimizer_hints: OptimizerHints::default(),
            pos: pos.clone(),
        })
    }

    /// Reports dotty's error on how JS calls member `m` defined by `stat`, `concrete` or not, of a
    /// non-native JS class (dotty's `transformValOrDefDefInJSType`): an `apply` method, a bracket
    /// access or call, an operator, each without `@JSName`; a parameterless `apply` is the lowering's
    /// error.
    fn check_js_class_member(&mut self, m: SymbolId, stat: TNodeId, concrete: bool) -> Result<()> {
        let at = self.l.tpd.span(stat);
        let message = match self.convention(m, at)? {
            Convention::Call if self.is_parameterless(m) => return Ok(()),
            Convention::Call if concrete => {
                "A non-native JS class cannot declare a concrete method named `apply` without `@JSName`"
            }
            Convention::Call => {
                "A non-native JS type can only declare an abstract method named `apply` without `@JSName` if it is the SAM of a trait that extends js.Function"
            }
            Convention::BracketAccess => "@JSBracketAccess is not allowed in non-native JS classes",
            Convention::BracketCall => "@JSBracketCall is not allowed in non-native JS classes",
            Convention::Unary(_) => {
                "A non-native JS class cannot declare a method named like a unary operation without `@JSName`"
            }
            Convention::Binary(_) => {
                "A non-native JS class cannot declare a method named like a binary operation without `@JSName`"
            }
            Convention::Method(_) | Convention::Property(_) => return Ok(()),
        };
        self.l.report_error(at, message);
        Ok(())
    }
}
