// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The call of a method JS calls through a dispatcher or an export, and of its default getters
//! (dotty's `genApplyForSingleExportedNonJSSuperCall`, `genResult`, `genCallDefaultGetter`).

use super::js_dispatch::{Exported, Registry, js_this};
use super::{Gen, ir};
use lower::Result;
use sjsir::{LocalIdent, LocalName, MemberNamespace, Position, Tree, TreeKind, Type};
use tasty::SymbolId;

/// The base of the locals of the Scala arguments of a dispatcher.
const PREP: &str = "prep";

impl Gen<'_, '_> {
    /// Calls `exported` with the Scala arguments of the JS arguments of `registry`, each in a
    /// local, its result boxed: on `this`, on its object for a top-level export, a constructor as
    /// `new`.
    pub fn gen_apply_for_exported(
        &mut self,
        exported: &Exported,
        registry: &Registry,
        pos: &Position,
    ) -> Result<Tree> {
        let mut stats = Vec::new();
        let mut refs = Vec::new();
        for i in 0..exported.params.len() {
            let rhs = self.gen_scala_arg((exported, i), registry, &refs, pos)?;
            let name = ir(LocalName::new(self.locals.fresh(Some(&format!("{PREP}{i}")))))?;
            let vtpe = rhs.tpe();
            refs.push(Tree::new(TreeKind::VarRef { name: name.clone(), tpe: vtpe.clone() }, pos.clone()));
            let name = LocalIdent { name, pos: pos.clone() };
            let def =
                TreeKind::VarDef { name, original_name: None, vtpe, mutable: false, rhs: Box::new(rhs) };
            stats.push(Tree::new(def, pos.clone()));
        }

        stats.push(self.gen_export_result(exported, refs, pos)?);
        Ok(Tree::block(stats, pos.clone()))
    }

    /// Calls `exported` with arguments `args`, its result boxed (dotty's `genResult`).
    fn gen_export_result(&mut self, exported: &Exported, args: Vec<Tree>, pos: &Position) -> Result<Tree> {
        let (m, class) = (exported.sym, self.class.expect("a class"));
        let call = if self.is_non_native_js_class(class) {
            self.apply_static(m, std::iter::once(js_this(pos)).chain(args).collect(), pos)?
        } else if self.l.u.is_constructor(m) {
            let (class_name, ctor) = (self.class_name(class)?, self.method_ident(m, pos)?);
            return Ok(Tree::new(TreeKind::New { class_name, ctor, args }, pos.clone()));
        } else {
            let receiver = match exported.static_ {
                true => self.load_module(self.l.u.symbol(m).owner.expect("a method's class"), pos.clone())?,
                false => self.gen_this(pos.clone()),
            };
            match self.l.u.symbol(m).is_private() {
                true => self.apply_method_statically(receiver, m, args, pos)?,
                false => self.apply_method(receiver, m, args, pos)?,
            }
        };
        let result = self.l.u.erased_method(m).1;
        Ok(super::boxes::boxed(call, &result, pos))
    }

    /// Calls default getter `getter` of `exported` with the first of arguments `prev` it takes
    /// (dotty's `genCallDefaultGetter`): a constructor's or a top-level export's on its object,
    /// `undefined` for a native JS one, a method's on `this`; a unit result followed by `undefined`.
    pub fn call_default_getter(
        &mut self,
        exported: &Exported,
        getter: SymbolId,
        prev: &[Tree],
        pos: &Position,
    ) -> Result<Tree> {
        let taken = self.l.u.erased_method(getter).0.len();
        let args = prev[..taken].to_vec();
        let module = self.l.u.symbol(getter).owner.expect("a default getter's object");
        let class = self.class.expect("a class");
        let on_module = self.l.u.is_constructor(exported.sym) || exported.static_;
        let call = match on_module {
            true if self.is_js_type(module) => Tree::new(TreeKind::Undefined, pos.clone()),
            true => {
                let receiver = self.load_module(module, pos.clone())?;
                self.apply_method(receiver, getter, args, pos)?
            }
            false if self.is_non_native_js_class(class) => {
                self.apply_static(getter, std::iter::once(js_this(pos)).chain(args).collect(), pos)?
            }
            false => {
                let this = self.gen_this(pos.clone());
                self.apply_method(this, getter, args, pos)?
            }
        };
        Ok(match call.tpe() {
            Type::Void => Tree::block(vec![call, Tree::new(TreeKind::Undefined, pos.clone())], pos.clone()),
            _ => call,
        })
    }
}

/// The namespace of a JS member, static or not.
pub fn namespace(static_: bool) -> MemberNamespace {
    match static_ {
        true => MemberNamespace::PublicStatic,
        false => MemberNamespace::Public,
    }
}
