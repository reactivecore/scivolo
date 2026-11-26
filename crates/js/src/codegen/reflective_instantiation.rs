// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The registration of the classes and objects `scala.scalajs.reflect.Reflect` instantiates.

use super::js_anon_parts::string;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    ApplyFlags, ClassName, Closure, ClosureFlags, MethodIdent, MethodName, Position, SimpleMethodName, Tree,
    TreeKind, Type, TypeRef,
};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::ABSTRACT;

/// The annotation of the classes whose subclasses and objects are registered.
pub const ENABLE_REFLECTIVE_INSTANTIATION: &str =
    "scala.scalajs.reflect.annotation.EnableReflectiveInstantiation";
/// The object registering them.
const REFLECT: &str = "scala.scalajs.reflect.Reflect$";
/// Its method registering an object.
const REGISTER_MODULE: &str = "registerLoadableModuleClass";
/// The classes of that method's parameters.
const REGISTER_MODULE_PARAMS: [&str; 3] =
    ["java.lang.String", "java.lang.Class", "scala.scalajs.js.Function0"];

impl Gen<'_, '_> {
    /// Generates the registration of class `sym` with `Reflect` when a base class of it is
    /// `@EnableReflectiveInstantiation` (dotty's `genRegisterReflectiveInstantiation`): a static
    /// object registers its name, class and a function loading it; another object, an abstract
    /// class and a trait are not registered. Refuses a concrete class, whose constructors would
    /// be registered.
    pub fn reflective_registration(
        &mut self,
        sym: SymbolId,
        span: Span,
        pos: &Position,
    ) -> Result<Option<Tree>> {
        let enabled = self
            .l
            .u
            .linearization(sym)
            .into_iter()
            .any(|b| self.l.u.is_annotated(b, ENABLE_REFLECTIVE_INSTANTIATION));
        let abstract_ = self.l.u.is_trait(sym) || self.l.u.symbol(sym).flags.has(ABSTRACT);
        if !enabled || abstract_ {
            return Ok(None);
        }
        if !self.l.u.is_module_class(sym) {
            return unsupported(span, "a class of an @EnableReflectiveInstantiation class on Scala.js");
        }
        if !self.l.u.is_static_module(sym) {
            return Ok(None);
        }

        let name = self.class_name(sym)?;
        let load = Tree::new(TreeKind::LoadModule(name.clone()), pos.clone());
        let loader = Closure {
            flags: ClosureFlags::ARROW,
            capture_params: Vec::new(),
            params: Vec::new(),
            rest_param: None,
            result_type: Type::Any,
            body: load,
            capture_values: Vec::new(),
        };
        let args = vec![
            string(&self.l.u.full_name(sym), pos),
            Tree::new(TreeKind::ClassOf(TypeRef::Class(name)), pos.clone()),
            Tree::new(TreeKind::Closure(Box::new(loader)), pos.clone()),
        ];
        let params = REGISTER_MODULE_PARAMS.iter().map(|c| Ok(TypeRef::Class(ir(ClassName::new(*c))?)));
        let params = params.collect::<Result<Vec<_>>>()?;
        let method = ir(MethodName::new(ir(SimpleMethodName::new(REGISTER_MODULE))?, params, TypeRef::VOID))?;
        let receiver = Box::new(Tree::new(TreeKind::LoadModule(ir(ClassName::new(REFLECT))?), pos.clone()));
        let method = MethodIdent { name: method, pos: pos.clone() };
        let kind = TreeKind::Apply { flags: ApplyFlags::default(), receiver, method, args, tpe: Type::Void };
        Ok(Some(Tree::new(kind, pos.clone())))
    }
}
