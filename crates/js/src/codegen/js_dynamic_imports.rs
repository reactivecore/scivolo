// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/backend/sjs/JSEncoding.scala
//! `runtime.dynamicImport(new $anon(...))` as a call of the static forwarder of the
//! `DynamicImportThunk` subclass `$anon`, which runs its `apply` in the module loaded for it.

use super::{Gen, ir, unsupported};
use lower::Result;
use names::nme;
use sjsir::{
    ApplyFlags, ClassName, MemberFlags, MemberNamespace, MethodDef, MethodIdent, MethodName, OptimizerHints,
    Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef, Version,
};
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

/// The class whose subclasses' `apply` runs in a dynamically loaded module.
const THUNK: &str = "scala.scalajs.runtime.DynamicImportThunk";
/// The simple name of the static forwarder of a `DynamicImportThunk` subclass.
const FORWARDER: &str = "dynamicImport$";

impl Gen<'_, '_> {
    /// Tells whether class `c` extends `DynamicImportThunk`.
    pub fn is_dynamic_import_thunk(&mut self, c: SymbolId) -> bool {
        let Some(thunk) = self.l.u.class_of_binary_name(THUNK) else { return false };
        c != thunk && self.l.u.linearization(c).contains(&thunk)
    }

    /// Generates `runtime.dynamicImport(arg)` of thunk instantiation `arg`, after statements it
    /// may follow (dotty's `genJSPrimitive` case `DYNAMIC_IMPORT`): the call of the thunk class's
    /// forwarder with the constructor's arguments.
    pub fn gen_dynamic_import(&mut self, arg: TNodeId, pos: &Position) -> Result<Tree> {
        let (mut stats, mut expr) = (Vec::new(), arg);
        loop {
            match *self.l.tpd.tree(expr) {
                T::Block { stats: s, expr: e } => {
                    stats.extend(self.l.tpd.items(s).to_vec());
                    expr = e;
                }
                T::Typed { expr: e, .. } => expr = e,
                _ => break,
            }
        }
        let at = self.l.tpd.span(arg);
        let T::Apply { fun, args } = *self.l.tpd.tree(expr) else {
            return unsupported(at, "a dynamic import of other than a thunk instantiation");
        };
        let (ctor, class) = match *self.l.tpd.tree(fun) {
            T::Select { qualifier, .. } if matches!(self.l.tpd.tree(qualifier), T::New { .. }) => {
                (self.l.tpd.sym(fun), self.l.u.class_symbol(self.l.tpd.tpe(qualifier)))
            }
            _ => (None, None),
        };
        let (Some(ctor), Some(class)) = (ctor, class) else {
            return unsupported(at, "a dynamic import of other than a thunk instantiation");
        };

        let mut trees = Vec::new();
        for s in stats {
            trees.push(self.gen_stat(s)?);
        }
        let class_name = self.class_name(class)?;
        let method = self.forwarder_ident(ctor, pos)?;
        let args = self.l.tpd.items(args).to_vec();
        let args = self.gen_args(ctor, &args)?;
        let flags = ApplyFlags::default();
        trees.push(Tree::new(TreeKind::ApplyDynamicImport { flags, class_name, method, args }, pos.clone()));
        Ok(Tree::block(trees, pos.clone()))
    }

    /// Generates the static forwarder of class `class` defined by `td` if it is a thunk class
    /// (dotty's `genDynamicImportForwarder`): `dynamicImport$` instantiating the class
    /// with its parameters, which have no position as the proxies of captures and outer
    /// parameters, and calling its `apply`.
    pub fn dynamic_import_forwarder(
        &mut self,
        class: SymbolId,
        td: TNodeId,
        pos: &Position,
    ) -> Result<Option<MethodDef>> {
        if !self.is_dynamic_import_thunk(class) {
            return Ok(None);
        }
        let constr = self.l.tpd.class_template(td).expect("a class template").constr;
        let outer = std::mem::take(&mut self.locals);
        let forwarder = self.gen_dynamic_import_forwarder(class, constr, pos);
        self.locals = outer;
        forwarder.map(Some)
    }

    fn gen_dynamic_import_forwarder(
        &mut self,
        class: SymbolId,
        constr: TNodeId,
        pos: &Position,
    ) -> Result<MethodDef> {
        let ctor = self.l.tpd.sym(constr).expect("a constructor's symbol");
        let mut params = self.gen_params(constr, ctor)?;
        for p in &mut params {
            (p.pos, p.name.pos) = (Position::none(), Position::none());
        }

        let refs = params
            .iter()
            .map(|p| {
                Tree::new(TreeKind::VarRef { name: p.name.name.clone(), tpe: p.ptpe.clone() }, pos.clone())
            })
            .collect();
        let class_name = self.class_name(class)?;
        let ctor_ident = self.method_ident(ctor, pos)?;
        let new = Tree::new(TreeKind::New { class_name, ctor: ctor_ident, args: refs }, pos.clone());
        let thunk = self.l.u.class_of_binary_name(THUNK).expect("the Scala.js runtime's DynamicImportThunk");
        let apply = self.l.u.decls_named(thunk, nme::APPLY)[0];
        let body = self.apply_method(new, apply, Vec::new(), pos)?;

        Ok(MethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::PublicStatic),
            name: self.forwarder_ident(ctor, pos)?,
            original_name: None,
            args: params,
            result_type: Type::Any,
            body: Some(body),
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos: pos.clone(),
        })
    }

    /// Names the static forwarder of the thunk class of constructor `ctor` (dotty's
    /// `encodeDynamicImportForwarderIdent`): `dynamicImport$` of the constructor's parameters,
    /// returning an `Object`.
    fn forwarder_ident(&mut self, ctor: SymbolId, pos: &Position) -> Result<MethodIdent> {
        let params = self.method_name(ctor)?.param_type_refs;
        let object = TypeRef::Class(ir(ClassName::new(sjsir::OBJECT_CLASS))?);
        let name = ir(MethodName::new(ir(SimpleMethodName::new(FORWARDER))?, params, object))?;
        Ok(MethodIdent { name, pos: pos.clone() })
    }
}
