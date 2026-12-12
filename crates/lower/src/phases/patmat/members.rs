// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//! The member selections plans make: `qual.m` typed as seen from `qual`, the selectors `_1`…
//! of a product, the test `!x.isEmpty`, the named field of a named tuple `get`.

use super::Translator;
use crate::Result;
use crate::phases::first_transform::is_pure;
use names::nme;
use syntax::ast::Span;
use tasty::tags::{FALSEconst, TRUEconst};
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::{Mark, TNodeId};

impl Translator<'_, '_> {
    /// `!scrutinee.isEmpty`; for an `isEmpty` of a constant type, `{ scrutinee.isEmpty; c }` of
    /// the constant `c` it negates, `c` alone for a pure path (dotty's `constToLiteral`).
    pub fn non_empty(&mut self, scrutinee: TNodeId) -> TNodeId {
        let tpe = self.l.tpd.tpe(scrutinee);
        let is_empty = self.member_named(tpe, nme::IS_EMPTY).expect("`isEmpty`");
        let empty = self.select_member(scrutinee, is_empty);
        let boolean = self.l.tpd.tpe(empty);
        let negated = match *self.l.u.ty(boolean) {
            Type::Constant(tag, _) if tag == TRUEconst || tag == FALSEconst => Some(tag == FALSEconst),
            _ => None,
        };
        let Some(negated) = negated else {
            let not = self.member_named(boolean, nme::UNARY_NOT).expect("`unary_!`");
            return self.select_member(empty, not);
        };
        let literal = self.l.boolean_literal(negated);
        match is_pure(self.l, empty) {
            true => literal,
            false => self.l.block(&[empty], literal, Span::NONE),
        }
    }

    /// `qual.m`, typed as `m` is seen from `qual`'s type, a parameterless method's result.
    pub fn select_member(&mut self, qual: TNodeId, m: SymbolId) -> TNodeId {
        let prefix = self.l.tpd.tpe(qual);
        let tpe = self.member_type(prefix, m);
        let select = self.l.select(qual, m, Span::NONE);
        self.l.tpd.get_mut(select).tpe = Some(tpe);
        self.l.positioned(select)
    }

    /// The type of `m` as seen from `prefix`, a parameterless method's result.
    fn member_type(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let info = self.l.u.member_info(prefix, m);
        self.l.u.method(info).filter(|m| m.params.is_empty()).map_or(info, |m| m.result)
    }

    /// Whether `args` is one pattern that was a named argument and an extractor result of type
    /// `result` has a `get` of a named tuple, whose field it then matches (dotty's
    /// `wasUnaryNamedTupleSelectArgForNamedTuple`).
    pub fn is_named_field_of_get(&mut self, result: TypeId, args: &[TNodeId]) -> bool {
        let [arg] = args else { return false };
        if !self.l.tpd.has_mark(*arg, Mark::WasNamedArg) {
            return false;
        }
        let Some(get) = self.member_named(result, nme::GET) else { return false };
        let get_type = self.member_type(result, get);
        self.named_tuple_values(get_type).is_some()
    }

    /// The selectors `_1`, `_2`… of type `tpe`, none unless it is a product if `product` (dotty's
    /// `productSelectors`, `productArity`).
    pub fn product_selectors(&mut self, tpe: TypeId, product: bool) -> Result<Vec<SymbolId>> {
        if product {
            let product_class = self.l.product()?;
            if !self.l.class_of(tpe).is_some_and(|c| self.l.u.derives_from(c, product_class)) {
                return Ok(Vec::new());
            }
        }
        let mut out = Vec::new();
        while let Some(s) = self.member_named(tpe, &format!("_{}", out.len() + 1)) {
            out.push(s);
        }
        Ok(out)
    }

    /// The parameterless method or the value of type `tpe`'s class or its bases named `name`.
    pub fn member_named(&mut self, tpe: TypeId, name: &str) -> Option<SymbolId> {
        let class = self.l.class_of(tpe)?;
        for base in self.l.u.linearization(class) {
            let found = self.l.u.decls_named(base, name);
            let member = |m: &SymbolId| match self.l.u.symbol(*m).kind {
                Kind::Val | Kind::Param => true,
                Kind::Def => {
                    let info = self.l.u.info(*m);
                    !self.l.u.method(info).is_some_and(|m| !m.params.is_empty())
                }
                _ => false,
            };
            if let Some(m) = found.into_iter().find(member) {
                return Some(m);
            }
        }
        None
    }
}
