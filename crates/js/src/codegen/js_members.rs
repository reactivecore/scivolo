// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The native JS vals and defs of Scala objects, `@js.native @JSGlobal def f(...) = js.native`:
//! their definitions and uses (dotty's `genJSNativeMemberDef`, `genJSNativeMemberSelectOrCall`).

use super::Gen;
use super::js_args::is_constructor_default_getter;
use lower::Result;
use names::name_kinds::DEFAULT_GETTER;
use sjsir::{JsNativeMemberDef, MemberFlags, MemberNamespace, Position, Tree, TreeKind};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree as T};

impl Gen<'_, '_> {
    /// Tells whether member `m` of a Scala class is a native JS val or def.
    pub fn is_native_member(&mut self, m: SymbolId) -> bool {
        !self.l.u.is_class(m) && !self.l.u.is_module(m) && self.is_native_js(m)
    }

    /// Tells whether `f` is the field of a native JS val or the val itself, which JS holds.
    pub fn is_native_field(&mut self, f: SymbolId) -> bool {
        let getter = self.l.field_getter(f).unwrap_or(f);
        self.is_native_member(getter)
    }

    /// Tells whether method `m` is a native JS def or the getter of a default argument of one
    /// (dotty's `isDefaultParamOfJSNativeDef`), which have no static forwarders.
    pub fn is_of_native_def(&mut self, m: SymbolId) -> bool {
        if self.is_native_js(m) {
            return true;
        }
        let name = self.l.u.symbol(m).name.clone();
        let Some((method, _)) =
            name.split_once(DEFAULT_GETTER).filter(|_| !is_constructor_default_getter(&name))
        else {
            return false;
        };
        let Some(owner) = self.l.u.symbol(m).owner else { return false };
        let decls = self.l.u.decl(owner, method).unwrap_or_default();
        decls.into_iter().any(|d| self.is_native_js(d))
    }

    /// Generates the definition of the native JS val or def class member `stat` defines, where JS
    /// has it, into the class's native members (dotty's `genJSNativeMemberDef`): of a val from its
    /// field, at its initial value in constructor `constr`, the getter left out. Tells whether
    /// `stat` is one.
    pub fn add_js_native_member_def(&mut self, stat: TNodeId, constr: TNodeId) -> Result<bool> {
        let Some(s) = self.l.tpd.sym(stat) else { return Ok(false) };
        let val = matches!(self.l.tpd.tree(stat), typer::tpd::Tree::ValDef { .. });
        let def = matches!(self.l.tpd.tree(stat), typer::tpd::Tree::DefDef { .. });
        let m = match () {
            _ if val && self.is_native_field(s) => self.l.field_getter(s).unwrap_or(s),
            _ if def && self.is_native_member(s) => match self.l.u.symbol(s).kind {
                Kind::Def => s,
                _ => return Ok(true),
            },
            _ => return Ok(false),
        };
        let initial = |g: &Self| {
            g.l.tpd.fold(None, constr, &mut |found, t| match *g.l.tpd.tree(t) {
                typer::tpd::Tree::Assign { lhs, rhs } if g.l.tpd.sym(lhs) == Some(s) => {
                    Some(g.l.tpd.span(rhs))
                }
                _ => found,
            })
        };
        let span = match val {
            true => initial(self),
            false => None,
        }
        .unwrap_or_else(|| self.l.tpd.span(stat));
        let pos = self.pos(span);
        let member = JsNativeMemberDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::PublicStatic),
            name: self.method_ident(m, &pos)?,
            js_native_load_spec: self.native_load_spec(m, span)?,
            pos,
        };
        self.native_members.push(member);
        Ok(true)
    }

    /// Tells whether `dd` is a default getter of a Scala object the IR leaves out (dotty's
    /// `isIgnorableDefaultParam`): of the constructor of its native JS companion class, or
    /// `= js.native` of a native JS def.
    pub fn is_ignorable_default_param(&mut self, dd: TNodeId) -> bool {
        let (Some(m), T::DefDef { rhs, .. }) = (self.l.tpd.sym(dd), self.l.tpd.tree(dd).clone()) else {
            return false;
        };
        let name = self.l.u.symbol(m).name.clone();
        let Some(owner) = self.l.u.symbol(m).owner.filter(|&o| self.l.u.is_module_class(o)) else {
            return false;
        };
        if !name.contains(DEFAULT_GETTER) {
            return false;
        }
        if is_constructor_default_getter(&name) {
            return self.l.u.companion_class(owner).is_some_and(|c| self.is_native_js(c));
        }
        let native_rhs = rhs.is_some_and(|r| {
            let fun = match *self.l.tpd.tree(r) {
                T::Apply { fun, .. } => self.called_fun(fun),
                _ => r,
            };
            self.l.tpd.sym(fun).is_some_and(|f| self.is_js_native_stub(f))
        });
        !self.is_js_type(owner) && self.is_of_native_def(m) && native_rhs
    }

    /// Generates reference or call `t` of native JS val or def `m` with `args` (dotty's
    /// `genJSNativeMemberSelectOrCall`): the member, called as a JS function unless it has no
    /// parameter lists, its result unboxed.
    pub fn gen_js_native_member_call(&mut self, t: TNodeId, m: SymbolId, args: &[TNodeId]) -> Result<Tree> {
        let (at, pos) = (self.l.tpd.span(t), self.pos_of(t));
        self.gen_js_native_member_ref(m, args, (at, pos))
    }

    /// `gen_js_native_member_call` of `m` with `args` at `at`, its tree at `pos`.
    pub fn gen_js_native_member_ref(
        &mut self,
        m: SymbolId,
        args: &[TNodeId],
        (at, pos): (Span, Position),
    ) -> Result<Tree> {
        let owner = self.l.u.symbol(m).owner.expect("a member's class");
        let class_name = self.class_name(owner)?;
        let member = self.method_ident(m, &pos)?;
        let value = Tree::new(TreeKind::SelectJsNativeMember { class_name, member }, pos.clone());
        let boxed = match self.is_parameterless(m) {
            true => value,
            false => {
                let args = self.gen_js_args(m, args, &pos)?;
                Tree::new(TreeKind::JsFunctionApply { fun: Box::new(value), args }, pos.clone())
            }
        };
        let result = self.l.u.erased_method(m).1;
        self.js_unbox(boxed, &result, at, pos)
    }
}
