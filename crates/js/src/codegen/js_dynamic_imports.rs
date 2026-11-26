// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Dynamic imports: calls of `runtime.dynamicImport(new Thunk(...))` and the static forwarders
//! of thunk classes they call (dotty's `genJSPrimitive` for `DYNAMIC_IMPORT`,
//! `genDynamicImportForwarder`).

use super::forwarders::param_ref;
use super::{Gen, ir, unsupported};
use lower::Result;
use names::nme;
use sjsir::{
    ApplyFlags, ClassName, MemberFlags, MemberNamespace, MethodDef, MethodIdent, MethodName, OptimizerHints,
    Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef, Version,
};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

/// The class of the thunks of dynamic imports.
const THUNK: &str = "scala.scalajs.runtime.DynamicImportThunk";
/// The simple name of the static forwarder of a thunk class.
const FORWARDER: &str = "dynamicImport$";

impl Gen<'_, '_> {
    /// Generates `runtime.dynamicImport(arg)`, `arg` statements then `new C(args)` of a thunk class
    /// `C`: the statements, then a dynamic import of `C`'s module calling its static forwarder
    /// with `args`.
    pub fn gen_dynamic_import(&mut self, arg: TNodeId, at: Span, pos: &Position) -> Result<Tree> {
        let mut stats = Vec::new();
        let mut expr = arg;
        loop {
            match *self.l.tpd.tree(expr) {
                T::Block { stats: s, expr: e } => {
                    for &stat in self.l.tpd.items(s).to_vec().iter() {
                        stats.push(self.gen_stat(stat)?);
                    }
                    expr = e;
                }
                T::Typed { expr: e, .. } => expr = e,
                _ => break,
            }
        }
        let T::Apply { fun, args } = *self.l.tpd.tree(expr) else {
            return unsupported(at, "a dynamic import of other than a new thunk on Scala.js");
        };
        let fun = self.called_fun(fun);
        let (T::Select { qualifier, .. }, Some(ctor)) = (self.l.tpd.tree(fun).clone(), self.l.tpd.sym(fun))
        else {
            return unsupported(at, "a dynamic import of other than a new thunk on Scala.js");
        };
        let Some(class) = self.l.u.class_symbol(self.l.tpd.tpe(qualifier)) else {
            return unsupported(at, "a dynamic import of other than a new thunk on Scala.js");
        };
        let args = self.l.tpd.items(args).to_vec();
        let args = self.gen_args(ctor, &args)?;
        let class_name = self.class_name(class)?;
        let method = MethodIdent { name: self.forwarder_name(ctor)?, pos: pos.clone() };
        let flags = ApplyFlags::default();
        stats.push(Tree::new(TreeKind::ApplyDynamicImport { flags, class_name, method, args }, pos.clone()));
        Ok(Tree::block(stats, pos.clone()))
    }

    /// Generates the static forwarder `dynamicImport$` of class `class` if it is a thunk of
    /// dynamic imports: `new C(params).apply()` of its primary constructor's parameters.
    pub fn dynamic_import_forwarder(&mut self, class: SymbolId, pos: &Position) -> Result<Option<MethodDef>> {
        let Some(thunk) = self.l.u.class_of_binary_name(THUNK) else { return Ok(None) };
        if !self.is_dynamic_import_thunk(class) {
            return Ok(None);
        }
        let Some(&ctor) = self.l.u.decls_named(class, nme::CONSTRUCTOR).first() else { return Ok(None) };
        let Some(&apply) = self.l.u.decls_named(thunk, nme::APPLY).first() else { return Ok(None) };
        let outer = std::mem::take(&mut self.locals);
        let forwarder = self.gen_dynamic_import_forwarder((class, ctor, apply), pos);
        self.locals = outer;
        forwarder.map(Some)
    }

    /// Tells whether class `class` is a thunk of dynamic imports, a subclass of
    /// `DynamicImportThunk`.
    pub fn is_dynamic_import_thunk(&mut self, class: SymbolId) -> bool {
        let thunk = self.l.u.class_of_binary_name(THUNK);
        thunk.is_some_and(|t| class != t && self.l.u.linearization(class).contains(&t))
    }

    fn gen_dynamic_import_forwarder(
        &mut self,
        (class, ctor, apply): (SymbolId, SymbolId, SymbolId),
        pos: &Position,
    ) -> Result<MethodDef> {
        let Some(constr) = self.unit_classes.get(&class).and_then(|&td| self.l.tpd.class_template(td)) else {
            return unsupported(Span::NONE, "a thunk of dynamic imports of another unit on Scala.js");
        };
        let mut args = self.gen_params(constr.constr, ctor)?;
        for a in &mut args {
            (a.pos, a.name.pos) = (Position::none(), Position::none());
        }
        let class_name = self.class_name(class)?;
        let new_ctor = self.method_ident(ctor, pos)?;
        let refs = args.iter().map(|a| Tree { pos: pos.clone(), ..param_ref(a) }).collect();
        let new = Tree::new(TreeKind::New { class_name, ctor: new_ctor, args: refs }, pos.clone());
        let body = self.apply_method(new, apply, Vec::new(), pos)?;
        Ok(MethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::PublicStatic),
            name: MethodIdent { name: self.forwarder_name(ctor)?, pos: pos.clone() },
            original_name: None,
            args,
            result_type: Type::Any,
            body: Some(body),
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos: pos.clone(),
        })
    }

    /// Names the static forwarder of the thunk class of constructor `ctor` (dotty's
    /// `encodeDynamicImportForwarderIdent`): `dynamicImport$` of its parameter types to `Object`.
    fn forwarder_name(&mut self, ctor: SymbolId) -> Result<MethodName> {
        let mut name = self.method_name(ctor)?;
        name.simple_name = ir(SimpleMethodName::new(FORWARDER))?;
        name.result_type_ref = TypeRef::Class(ir(ClassName::new(sjsir::OBJECT_CLASS))?);
        Ok(name)
    }
}
