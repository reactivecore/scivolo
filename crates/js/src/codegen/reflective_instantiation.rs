// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The registration of the classes and objects `scala.scalajs.reflect.Reflect` instantiates.

use super::encode::type_ref;
use super::forwarders::param_ref;
use super::js_anon_parts::string;
use super::{Gen, ir};
use lower::Result;
use names::nme;
use sjsir::{
    ApplyFlags, ClassName, Closure, ClosureFlags, LocalIdent, LocalName, MethodIdent, MethodName, ParamDef,
    Position, SimpleMethodName, Tree, TreeKind, TreeOrJsSpread, Type, TypeRef,
};
use tasty::tags::{ABSTRACT, PRIVATE, PROTECTED};
use tasty::{Kind, SymbolId};

/// The annotation of the classes whose subclasses and objects are registered.
pub const ENABLE_REFLECTIVE_INSTANTIATION: &str =
    "scala.scalajs.reflect.annotation.EnableReflectiveInstantiation";
/// The object registering them.
const REFLECT: &str = "scala.scalajs.reflect.Reflect$";
/// Its method registering an object, and the classes of its parameters.
const REGISTER_MODULE: (&str, [&str; 3]) =
    ("registerLoadableModuleClass", ["java.lang.String", "java.lang.Class", "scala.scalajs.js.Function0"]);
/// Its method registering a class, and the classes of its parameters.
const REGISTER_CLASS: (&str, [&str; 3]) =
    ("registerInstantiatableClass", ["java.lang.String", "java.lang.Class", "scala.scalajs.js.Array"]);

impl Gen<'_, '_> {
    /// Generates the registration of class `sym` with `Reflect` when a base class of it is
    /// `@EnableReflectiveInstantiation` (dotty's `genRegisterReflectiveInstantiation`): a static
    /// object registers its name, class and a function loading it; a class its name, class and,
    /// for each public constructor, the classes of its parameters and a function calling it. A
    /// nested object, a local class and an abstract class or one without public constructors are
    /// not registered.
    pub fn reflective_registration(&mut self, sym: SymbolId, pos: &Position) -> Result<Option<Tree>> {
        let enabled = self
            .l
            .u
            .linearization(sym)
            .into_iter()
            .any(|b| self.l.u.is_annotated(b, ENABLE_REFLECTIVE_INSTANTIATION));
        let local = self
            .l
            .original_owner(sym)
            .is_some_and(|o| !matches!(self.l.u.symbol(o).kind, Kind::Class | Kind::Package));
        let nested_module = self.l.u.is_module_class(sym) && !self.l.u.is_static_module(sym);
        if !enabled || local || nested_module || self.l.u.is_trait(sym) {
            return Ok(None);
        }

        let name = self.class_name(sym)?;
        let (register, last) = match self.l.u.is_module_class(sym) {
            true => {
                let load = Tree::new(TreeKind::LoadModule(name.clone()), pos.clone());
                (REGISTER_MODULE, arrow(Vec::new(), load, pos))
            }
            false => {
                let ctors = self.registered_constructors(sym, pos)?;
                if ctors.is_empty() {
                    return Ok(None);
                }
                (REGISTER_CLASS, js_array(ctors, pos))
            }
        };
        let args = vec![
            string(name.as_str(), pos),
            Tree::new(TreeKind::ClassOf(TypeRef::Class(name)), pos.clone()),
            last,
        ];
        let (method, params) = register;
        let params = params.iter().map(|c| Ok(TypeRef::Class(ir(ClassName::new(*c))?)));
        let params = params.collect::<Result<Vec<_>>>()?;
        let method = ir(MethodName::new(ir(SimpleMethodName::new(method))?, params, TypeRef::VOID))?;
        let receiver = Box::new(Tree::new(TreeKind::LoadModule(ir(ClassName::new(REFLECT))?), pos.clone()));
        let method = MethodIdent { name: method, pos: pos.clone() };
        let kind = TreeKind::Apply { flags: ApplyFlags::default(), receiver, method, args, tpe: Type::Void };
        Ok(Some(Tree::new(kind, pos.clone())))
    }

    /// Generates `[[classOf[P1], ..], (p1, ..) => new C(p1, ..)]` for each public constructor of
    /// class `sym` unless it is abstract (dotty's `genRegisterReflectiveInstantiationForNormalClass`),
    /// the parameters unboxed from their JS values, their names fresh per constructor; the last
    /// declared constructor first, as dotty's scope lists them.
    fn registered_constructors(&mut self, sym: SymbolId, pos: &Position) -> Result<Vec<Tree>> {
        if self.l.u.symbol(sym).flags.has(ABSTRACT) {
            return Ok(Vec::new());
        }
        let ctors = self.l.u.decls_named(sym, nme::CONSTRUCTOR);
        let ctors = ctors.into_iter().rev().filter(|&c| {
            let flags = self.l.u.symbol(c).flags;
            !flags.has(PRIVATE) && !flags.has(PROTECTED)
        });
        let mut out = Vec::new();
        for ctor in ctors.collect::<Vec<_>>() {
            let outer = std::mem::take(&mut self.locals);
            let info = self.constructor_info(sym, ctor, pos);
            self.locals = outer;
            out.push(info?);
        }
        Ok(out)
    }

    fn constructor_info(&mut self, sym: SymbolId, ctor: SymbolId, pos: &Position) -> Result<Tree> {
        let (types, _) = self.l.u.erased_method(ctor);
        let names = self.param_names(ctor);
        let (mut classes, mut params, mut args) = (Vec::new(), Vec::new(), Vec::new());
        for (n, t) in names.iter().zip(&types) {
            classes.push(Tree::new(TreeKind::ClassOf(type_ref(t)?), pos.clone()));
            let local = ir(LocalName::new(self.locals.fresh(Some(&tasty::encode(n)))))?;
            let name = LocalIdent { name: local, pos: pos.clone() };
            let p = ParamDef { name, original_name: None, ptpe: Type::Any, mutable: false, pos: pos.clone() };
            args.push(self.js_unbox(param_ref(&p), t, pos.clone())?);
            params.push(p);
        }
        let class_name = self.class_name(sym)?;
        let ctor = self.method_ident(ctor, pos)?;
        let new = Tree::new(TreeKind::New { class_name, ctor, args }, pos.clone());
        Ok(js_array(vec![js_array(classes, pos), arrow(params, new, pos)], pos))
    }
}

/// An arrow function of `params` returning `body`.
fn arrow(params: Vec<ParamDef>, body: Tree, pos: &Position) -> Tree {
    let closure = Closure {
        flags: ClosureFlags::ARROW,
        capture_params: Vec::new(),
        params,
        rest_param: None,
        result_type: Type::Any,
        body,
        capture_values: Vec::new(),
    };
    Tree::new(TreeKind::Closure(Box::new(closure)), pos.clone())
}

/// The JS array of `elems`.
fn js_array(elems: Vec<Tree>, pos: &Position) -> Tree {
    Tree::new(TreeKind::JsArrayConstr(elems.into_iter().map(TreeOrJsSpread::Tree).collect()), pos.clone())
}
