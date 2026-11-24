// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The native JS defs of Scala objects, `@js.native @JSGlobal def f(...) = js.native`: their
//! definitions and calls (dotty's `genJSNativeMemberDef`, `genJSNativeMemberSelectOrCall`).

use super::{Gen, unsupported};
use lower::Result;
use names::name_kinds::{DEFAULT_GETTER, DEFAULT_GETTER_INIT};
use sjsir::{JsNativeMemberDef, MemberFlags, MemberNamespace, Tree, TreeKind};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
use typer::tpd::TNodeId;

impl Gen<'_, '_> {
    /// Tells whether member `m` of a Scala class is a native JS val or def.
    pub fn is_native_member(&mut self, m: SymbolId) -> bool {
        !self.l.u.is_class(m) && !self.l.u.is_module(m) && self.is_native_js(m)
    }

    /// Tells whether method `m` is a native JS def or the getter of a default argument of one
    /// (dotty's `isDefaultParamOfJSNativeDef`), which have no static forwarders.
    pub fn is_of_native_def(&mut self, m: SymbolId) -> bool {
        if self.is_native_js(m) {
            return true;
        }
        let name = self.l.u.symbol(m).name.clone();
        let Some((method, _)) = name.split_once(DEFAULT_GETTER).filter(|(n, _)| *n != DEFAULT_GETTER_INIT)
        else {
            return false;
        };
        let Some(owner) = self.l.u.symbol(m).owner else { return false };
        let decls = self.l.u.decl(owner, method).unwrap_or_default();
        decls.into_iter().any(|d| self.is_native_js(d))
    }

    /// Generates the definition of native JS def `m` at `span`, where JS has it, into the class's
    /// native members (dotty's `genJSNativeMemberDef`). Refuses a native JS val.
    pub fn add_js_native_member_def(&mut self, m: SymbolId, span: Span) -> Result<()> {
        if self.l.u.symbol(m).kind != Kind::Def {
            return unsupported(span, "a native JS val of a Scala object on Scala.js");
        }
        let pos = self.pos(span);
        let member = JsNativeMemberDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::PublicStatic),
            name: self.method_ident(m, &pos)?,
            js_native_load_spec: self.native_load_spec(m, span)?,
            pos,
        };
        self.native_members.push(member);
        Ok(())
    }

    /// Generates call `t` of native JS def `m` with `args` (dotty's
    /// `genJSNativeMemberSelectOrCall`): the member called as a JS function, its result unboxed.
    /// Refuses a native JS val.
    pub fn gen_js_native_member_call(&mut self, t: TNodeId, m: SymbolId, args: &[TNodeId]) -> Result<Tree> {
        let (at, pos) = (self.l.tpd.span(t), self.pos_of(t));
        if self.l.u.symbol(m).kind != Kind::Def {
            return unsupported(at, "a native JS val of a Scala object on Scala.js");
        }
        let owner = self.l.u.symbol(m).owner.expect("a member's class");
        let class_name = self.class_name(owner)?;
        let member = self.method_ident(m, &pos)?;
        let value = Tree::new(TreeKind::SelectJsNativeMember { class_name, member }, pos.clone());
        let boxed = match self.is_parameterless(m) {
            true => value,
            false => {
                let args = self.gen_js_args(m, args)?;
                Tree::new(TreeKind::JsFunctionApply { fun: Box::new(value), args }, pos.clone())
            }
        };
        let result = self.l.u.erased_method(m).1;
        self.js_unbox(boxed, &result, at, pos)
    }
}
