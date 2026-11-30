// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The call of a method JS calls through a dispatcher or an export, and of its default getters
//! (dotty's `genApplyForSingleExportedNonJSSuperCall`, `genResult`, `genCallDefaultGetter`).

use super::js_dispatch::{Exported, Registry, js_this};
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{LocalIdent, LocalName, MemberNamespace, Position, Tree, TreeKind, Type};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::defn::JS_OPTIONAL;

/// The base of the locals of the Scala arguments of a dispatcher.
const PREP: &str = "prep";

impl Gen<'_, '_> {
    /// Calls `exported` with the Scala arguments of the JS arguments of `registry`, each in a
    /// local, its result boxed: on `this`, on its object for a top-level export, a constructor as
    /// `new`; a method of a JS super class as a JS super call.
    pub fn gen_apply_for_exported(
        &mut self,
        exported: &Exported,
        registry: &Registry,
        pos: &Position,
    ) -> Result<Tree> {
        let class = self.class.expect("a class");
        let inherited = self.l.u.symbol(exported.sym).owner != Some(class);
        if inherited && self.is_non_native_js_class(class) {
            return self.gen_js_super_forward(exported, registry, pos);
        }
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
        let result = self.js_erased_method(m).1;
        self.js_boxed(call, &result, pos)
    }

    /// Calls default getter `getter` of `exported` with the first of arguments `prev` it takes
    /// (dotty's `genCallDefaultGetter`), on the target: a constructor's or a top-level export's
    /// object, else `this`. On a JS target, a getter of a non-native JS type is called statically,
    /// one of a native JS type or of a non-native JS trait (`@JSOptional`) is `undefined`. A unit
    /// result is followed by `undefined`. The object of a nested class's constructor is reached
    /// through its outer instance at `outer_at`.
    pub fn call_default_getter(
        &mut self,
        exported: &Exported,
        getter: SymbolId,
        prev: &[Tree],
        (pos, outer_at): (&Position, &Position),
    ) -> Result<Tree> {
        let taken = self.l.u.erased_method(getter).0.len();
        let args = prev[..taken].to_vec();
        let owner = self.l.u.symbol(getter).owner.expect("a default getter's owner");
        let on_module = self.l.u.is_constructor(exported.sym) || exported.static_;
        let target = if on_module { owner } else { self.class.expect("a class") };
        let target_js = self.is_js_type(target);
        let non_native = self.is_js_type(owner) && !self.is_native_js(owner);
        if target_js
            && (!non_native || self.l.u.is_trait(owner) || self.l.u.is_annotated(getter, JS_OPTIONAL))
        {
            return Ok(Tree::new(TreeKind::Undefined, pos.clone()));
        }
        let receiver = match on_module {
            true if self.l.u.is_static_module(owner) => self.load_module(owner, pos.clone())?,
            true => self.inner_module(owner, (pos, outer_at))?,
            false if target_js => js_this(pos),
            false => self.gen_this(pos.clone()),
        };
        let call = match target_js {
            true => self.apply_static(getter, std::iter::once(receiver).chain(args).collect(), pos)?,
            false => self.apply_method(receiver, getter, args, pos)?,
        };
        Ok(match call.tpe() {
            Type::Void => Tree::block(vec![call, Tree::new(TreeKind::Undefined, pos.clone())], pos.clone()),
            _ => call,
        })
    }

    /// Loads object class `module` of a class through its accessor on the outer instance the
    /// constructor being generated captures (dotty's module accessor of `genCallDefaultGetter`):
    /// found by its unexpanded name, called statically in a JS class. Refuses an object of a
    /// constructor capturing no outer instance.
    fn inner_module(&mut self, module: SymbolId, (pos, outer_at): (&Position, &Position)) -> Result<Tree> {
        let outer_class = self.l.u.symbol(module).owner.expect("an object's owner");
        let name = self.l.u.symbol(module).name.trim_end_matches('$').to_owned();
        let decls = self.l.u.symbol(outer_class).decls.clone();
        let accessor = decls.into_iter().find(|&d| {
            self.l.u.is_module(d) && self.l.unexpanded_name(d).unwrap_or(&self.l.u.symbol(d).name) == name
        });
        let (Some(accessor), Some(&(outer, _))) = (accessor, self.js_class_captures.first()) else {
            return unsupported(Span::NONE, "a default argument of a nested class's constructor on Scala.js");
        };
        let receiver = self.var_ref(outer, outer_at.clone())?;
        match self.is_js_type(outer_class) {
            true => self.apply_static(accessor, vec![receiver], pos),
            false if self.l.u.symbol(accessor).is_private() => {
                self.apply_method_statically(receiver, accessor, Vec::new(), pos)
            }
            false => self.apply_method(receiver, accessor, Vec::new(), pos),
        }
    }
}

/// The namespace of a JS member, static or not.
pub fn namespace(static_: bool) -> MemberNamespace {
    match static_ {
        true => MemberNamespace::PublicStatic,
        false => MemberNamespace::Public,
    }
}
