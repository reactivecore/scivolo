// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! `new Array[T](n)` of a generic `T` as `scala.runtime.Arrays.newGenericArray[T](n)`, which
//! takes a class tag (dotty's `convertNewGenericArray`).

use super::{Refusal, Typer};
use crate::ctx::{Ctx, Mode};
use crate::defn::{ARRAY, CLASS_TAG};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use tasty::tags::{INLINE, OPAQUE};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Rewrites `new Array[T](n)` in `ctx` as `newGenericArray[T](n)` when `T` is generic or,
    /// outside inline methods, when arrays of `T` erase to `Object`; refuses the latter without a
    /// `ClassTag[T]` in scope.
    pub fn converted_new_generic_array(&mut self, tree: TNodeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
        let T::Apply { fun, args } = *self.tpd.tree(tree) else { return Ok(tree) };
        let T::TypeApply { fun: ctor, args: targs } = *self.tpd.tree(fun) else { return Ok(tree) };
        let &[targ] = self.tpd.items(targs) else { return Ok(tree) };
        let Some(s) = self.tpd.sym(ctor).filter(|&s| self.u.symbol(s).name == nme::CONSTRUCTOR) else {
            return Ok(tree);
        };
        let array = self.defn.array(self.u).map_err(|_| Refusal::gap(ARRAY))?;
        if self.u.symbol(s).owner != Some(array) {
            return Ok(tree);
        }
        let tpe = self.tpd.tpe(tree);
        self.fully_defined_as(tpe, true)?;
        let elem = self.zonk(self.tpd.tpe(targ));
        let in_inline_method = std::iter::successors(Some(ctx.owner), |&o| self.u.symbol(o).owner).any(|o| {
            let s = self.u.symbol(o);
            s.kind == Kind::Def && s.flags.has(INLINE)
        });
        if !self.is_generic_array_arg(elem, array, !in_inline_method) {
            return Ok(tree);
        }
        if !self.is_generic_array_arg(elem, array, false) {
            self.given_class_tag(elem, tree, ctx)?;
        }
        let module = self.resolve_full_name("scala.runtime.Arrays", false);
        let module = module.ok_or(Refusal::gap("scala.runtime.Arrays"))?;
        let method = self.resolve_full_name("scala.runtime.Arrays$.newGenericArray", false);
        let method = method.ok_or(Refusal::gap("scala.runtime.Arrays.newGenericArray"))?;
        let span = self.tpd.span(tree);
        let qual = self.build().static_ident(module, span.start_pos());
        let select = self.build().select(qual, method, span);
        let poly = self.instantiated(select, &[elem])?;
        let result = self.u.method(poly).map(|m| m.result).ok_or(Refusal::gap("newGenericArray"))?;
        let type_apply = self.build().type_apply(select, &[targ], poly, span);
        let args = self.tpd.items(args).to_vec();
        Ok(self.build().apply(type_apply, &args, result, span))
    }

    /// Checks that `ctx` has a `ClassTag[elem]` other than a synthesized one for `tree`.
    fn given_class_tag(&mut self, elem: TypeId, tree: TNodeId, ctx: Ctx) -> Result<(), Refusal> {
        let class_tag = self.resolve_full_name(CLASS_TAG, true).ok_or(Refusal::gap("ClassTag"))?;
        let wanted = crate::defn::applied(self.u, class_tag, vec![elem]);
        let at = self.tpd.span(tree);
        match self.implicit_arg(wanted, at, ctx.with_mode(Mode::NO_SYNTHESIS), 0) {
            Ok(_) => Ok(()),
            Err(_) => {
                Err(Refusal::gap("new Array of an element erased to Object without a ClassTag in scope"))
            }
        }
    }

    /// Whether `t` is `Array[...[U]]` of a generic `U` (dotty's `isGenericArrayArg`) or, if
    /// `erased`, of a `U` whose arrays erase to `Object`, such as `F[Int]` of a type parameter
    /// `F[_]`; `array` is the class `Array`.
    fn is_generic_array_arg(&mut self, t: TypeId, array: SymbolId, erased: bool) -> bool {
        let t = self.u.dealias(t);
        match self.u.applied(t).map(|(tycon, args)| (tycon, args.first().copied())) {
            Some((tycon, first)) if self.u.class_symbol(tycon) == Some(array) => {
                first.is_some_and(|a| self.is_generic_array_arg(a, array, erased))
            }
            _ => self.is_generic(t, 16) || erased && self.u.is_generic(t),
        }
    }

    /// Whether `t` is an abstract type, a type parameter, or another generic type (dotty's
    /// `TypeErasure.isGeneric`).
    fn is_generic(&mut self, t: TypeId, depth: u32) -> bool {
        let Some(depth) = depth.checked_sub(1) else { return false };
        let t = self.u.dealias(t);
        match *self.u.ty(t) {
            Type::Sym(_, s) if self.u.symbol(s).flags.has(OPAQUE) => {
                let info = self.u.info(s);
                let alias = self.u.type_alias(info);
                alias.is_some_and(|a| self.is_generic(a, depth))
            }
            Type::Sym(_, s) if self.u.is_type_symbol(s) => self.u.symbol(s).kind != Kind::Class,
            Type::Param(..) | Type::Local(..) => true,
            Type::And(a, b) | Type::Or(a, b, _) => self.is_generic(a, depth) || self.is_generic(b, depth),
            Type::Annotated(a, _) => self.is_generic(a, depth),
            Type::Applied(tycon, _) => match self.u.sym_of(tycon) {
                Some(s) if matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam) => {
                    self.complete(s);
                    let info = self.u.info(s);
                    let Some(hi) = self.u.bounds(info).map(|(_, hi)| hi).or_else(|| self.u.type_alias(info))
                    else {
                        return true;
                    };
                    self.is_generic(self.u.lambda(hi).map_or(hi, |l| l.result), depth)
                }
                _ => self.is_generic(tycon, depth),
            },
            _ => false,
        }
    }
}
