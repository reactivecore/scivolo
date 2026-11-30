// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Opaque types whose aliases are needed while they are being completed (dotty's `LazyRef` in
//! the opaque refinements of a class's self type, `opaqueToBounds`).

use crate::ctx::Ctx;
use crate::symbols::Completion;
use crate::tpd::TNodeId;
use crate::typer::Typer;
use syntax::ast::{NodeId, Span};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Checks type tree `id`, typed as `typed`, that refers to an opaque type `A` being
    /// completed, through the `this` of its class from inside it:
    /// - while `A`'s right-hand side is typed, as `A` in `type B = List[A]` of
    ///   `object O { opaque type A = List[B]; type B = List[A] }`, it fixes `A`'s alias, which
    ///   makes `A` cyclic once its info is checked (dotty's `adaptType` forcing the `LazyRef`);
    /// - while `A`'s info is checked for cycles, as `A` in `type B = A` of
    ///   `object O { opaque type A = B; type B = A }`, it is a cyclic reference at `id`.
    ///
    /// A reference to an opaque type reported cyclic, typed after that, is a cyclic reference too.
    pub fn check_opaque_not_completing(&mut self, id: NodeId, typed: TNodeId, ctx: Ctx) {
        let Some(s) = self.tpd.sym(typed) else { return };
        if let Some(&(_, typed_before)) = self.syms.cyclic_opaques.iter().find(|&&(c, _)| c == s) {
            if typed.index() >= typed_before {
                self.cyclic_opaque_ref(id, typed, s);
            }
            return;
        }
        if !self.is_opaque_completing(s) || !self.through_own_this(s, self.tpd.tpe(typed), ctx) {
            return;
        }
        if self.syms.checking.contains(&s) {
            self.cyclic_opaque_ref(id, typed, s);
        } else {
            self.force_opaque_alias(s);
        }
    }

    /// The info of type definition `s` as its cycle check reads it: the alias of an opaque type,
    /// whose alias is fixed if `s` is being completed (dotty's `opaqueAlias` forcing the
    /// `LazyRef`), else its info.
    pub fn checked_info(&mut self, s: SymbolId) -> TypeId {
        if self.is_opaque_completing(s) {
            self.force_opaque_alias(s);
        }
        match self.u.opaque_alias(s) {
            Some(alias) => self.u.intern_type(Type::Alias(alias)),
            None => self.u.info(s),
        }
    }

    /// Reports opaque type `sym` of definition `tree`, checked for cycles, if its alias was
    /// fixed while its right-hand side was typed, and gives it an error info (dotty's
    /// `setAlias` finding its `LazyRef` completed).
    pub fn check_opaque_not_forced(&mut self, sym: SymbolId, tree: NodeId) {
        let Some(i) = self.syms.forced_opaques.iter().position(|&s| s == sym) else { return };
        self.syms.forced_opaques.remove(i);
        let info = self.u.info(sym);
        if matches!(self.u.ty(info), Type::Error) {
            return;
        }
        let denot = format!("type {}", self.u.symbol(sym).name);
        self.report_cyclic_reference(self.ast.span(tree).focus(), &denot);
        let error = self.u.intern_type(Type::Error);
        self.u.set_info(sym, error);
        self.syms.cyclic_opaques.push((sym, self.tpd.len()));
    }

    /// Reports at `span` of class `cls`, unless it is a trait, its first opaque type reported
    /// cyclic, and returns whether it did (dotty's `implementDeferredGivens` completing it).
    pub fn report_cyclic_opaques(&mut self, cls: SymbolId, span: Span) -> bool {
        let owned = self.syms.cyclic_opaques.iter().find(|&&(s, _)| self.u.symbol(s).owner == Some(cls));
        let Some(&(s, _)) = owned.filter(|_| !self.u.is_trait(cls)) else { return false };
        let denot = format!("type {}", self.u.symbol(s).name);
        self.report_cyclic_reference(span, &denot);
        true
    }

    fn force_opaque_alias(&mut self, s: SymbolId) {
        if !self.syms.forced_opaques.contains(&s) {
            self.syms.forced_opaques.push(s);
        }
    }

    fn cyclic_opaque_ref(&mut self, id: NodeId, typed: TNodeId, s: SymbolId) {
        self.tpd.get_mut(typed).tpe = Some(self.u.intern_type(Type::Error));
        let denot = format!("type {}", self.u.symbol(s).name);
        self.report_cyclic_reference(self.ast.span(id).focus(), &denot);
    }

    /// Whether `s` is an opaque type member of a class whose definition is being typed.
    fn is_opaque_completing(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        sym.kind == Kind::Type
            && sym.flags.has(tasty::tags::OPAQUE)
            && sym.owner.is_some_and(|o| self.u.is_class(o))
            && matches!(self.syms.completions.get(&s), Some(Completion::Completing(_)))
    }

    /// Whether reference `t` to `s`, typed in `ctx`, sees `s` through the `this` of its class,
    /// or the object that is that class, from inside it (dotty's opaque refinements of the self
    /// type).
    fn through_own_this(&mut self, s: SymbolId, t: TypeId, ctx: Ctx) -> bool {
        let Some(owner) = self.u.symbol(s).owner else { return false };
        let pre = match *self.u.ty(t) {
            Type::Sym(Some(pre), _) | Type::TypeRef(pre, _) => pre,
            _ => return false,
        };
        let seen = match *self.u.ty(pre) {
            Type::This(c) => self.u.class_symbol(c) == Some(owner),
            Type::Sym(_, m) => self.u.module_class(m) == Some(owner),
            _ => false,
        };
        seen && crate::sealed::is_contained_in(self.u, ctx.owner, owner)
    }
}
