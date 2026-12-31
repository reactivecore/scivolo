// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! The unchecked warning of type patterns (dotty's `TypeTestsCasts.checkTypePattern`).

use super::exhaustivity::project::is_case_class_unapply;
use super::irrefutable::UNCHECKED;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use std::borrow::Cow;
use syntax::ast::Span;
use syntax::diag::{Category, ErrorMessageId, Message, MessageId};
use tasty::{ANY, NOTHING, NullMode, Type, TypeId};

const ABSTRACT: &str = "it refers to an abstract type member or type parameter";

impl Typer<'_> {
    /// Warns as `warn_unchecked_type_test` about a pattern typed in context `ctx`, unless it is in
    /// a quote, a case of `summonFrom` or an inline match, or an inline method, also a local one,
    /// whose expansions `check_type_tests` checks.
    pub fn warn_unchecked_pattern(&mut self, pt: Pt, (tpe, trusted): (TypeId, bool), span: Span, ctx: Ctx) {
        let inline = ctx.mode.is(Mode::INLINE_CASE) || self.enclosing_inline(ctx.owner).is_some();
        if ctx.staging <= 0 && !inline {
            self.warn_unchecked_type_test(pt, (tpe, trusted), span);
        }
    }

    /// Warns at `span`, as dotty's unchecked warning, about testing a value of type `pt` for
    /// `tpe` that refers to an abstract type, is a refinement, a class of the method the value's
    /// type does not see or has type arguments the value's type does not determine
    /// (`case v: List[T]` on `Any`), unless `pt` conforms or is `@unchecked`, also as the selector
    /// of the match whose case's pattern this is; pattern-bound and `@unchecked` arguments count
    /// as determined, all of a class whose type arguments are `trusted`, those inferred for the
    /// extractor of a case class. The GADT bounds of the cases being typed do not count and `null`
    /// is of every class type, as erasure sees them. A `span` in another source than the unit's
    /// gives no position.
    pub fn warn_unchecked_type_test(&mut self, pt: Pt, (tpe, trusted): (TypeId, bool), span: Span) {
        let Pt::Type(p) = pt else { return };
        if self.is_unchecked(p) || self.pattern.unchecked_selector == Some(p) {
            return;
        }
        let x = self.u.widen(p);
        let replaced = self.replace_p(tpe);
        let gadt = std::mem::take(self.u.gadt_mut());
        let nulls = self.u.null_mode();
        self.u.set_null_mode(NullMode { safe: false, ..nulls });
        let why = self.unchecked_reason(x, replaced, trusted);
        self.u.set_null_mode(nulls);
        *self.u.gadt_mut() = gadt;
        let Some(why) = why else { return };
        let shown = self.plain_text(tpe).unwrap_or_else(|| self.u.show_user(tpe));
        let text = format!("the type test for {shown} cannot be checked at runtime because {why}");
        let id =
            MessageId { code: ErrorMessageId::UncheckedTypePattern, kind: "Pattern Match", explained: true };
        let message = Message { text, id: Some(id) };
        let span = span.without_inlined_call();
        let erasure = &mut self.late.erasure;
        match span.exists() && !span.is_in_other_source() {
            true => erasure.conditional_warning_at(
                Category::Unchecked,
                span.start(),
                span.end(),
                span.point(),
                message,
                None,
            ),
            false => erasure.conditional_warning_unpositioned(Category::Unchecked, message),
        }
    }

    /// Tells whether the type arguments of extractor pattern `unapply` are trusted: it calls the
    /// synthetic `unapply` of a case class without written type arguments (dotty's `isTrusted`).
    pub fn is_trusted_extractor(&mut self, unapply: TNodeId) -> bool {
        let T::UnApply { fun, .. } = *self.tpd.tree(unapply) else { return false };
        let written = match *self.tpd.tree(fun) {
            T::TypeApply { fun, args } => {
                let of = self.tpd.span(fun);
                self.tpd.items(args).iter().any(|&a| {
                    let span = self.tpd.span(a);
                    span.exists() && span.start() != span.end() && !of.contains(span)
                })
            }
            _ => false,
        };
        let method = self.tpd.sym(self.tpd.meth_part(fun));
        !written && method.is_some_and(|m| is_case_class_unapply(self, m))
    }

    /// Why a value of type `x` cannot be tested for `p` at runtime, whose type arguments may be
    /// `trusted` (dotty's `whyUncheckable`, its `recur`); none where `p` is `@unchecked`.
    fn unchecked_reason(&mut self, x: TypeId, p: TypeId, trusted: bool) -> Option<Cow<'static, str>> {
        if self.u.is_subtype(x, p) || self.is_unchecked(p) || self.u.bounds(p).is_some() {
            return None;
        }
        if let Some(tycon) = self.u.applied(p).and_then(|(c, _)| self.u.sym_of(c)) {
            self.complete(tycon);
        }
        let p = self.dealiased(p);
        let ty = *self.u.ty(p);
        let tycon = self.u.applied(p).map_or(p, |(tycon, _)| tycon);
        match ty {
            _ if self.is_abstract_type(tycon) => Some(ABSTRACT.into()),
            Type::Applied(tycon, args) if self.is_array(tycon) => {
                let elem = self.u.types_of(args)[0];
                let x_applied = self.u.applied(x).map(|(c, a)| (c, a[0]));
                let x_elem = match x_applied {
                    Some((c, e)) if self.is_array(c) => e,
                    _ => ANY,
                };
                self.unchecked_reason(x_elem, elem, trusted)
            }
            Type::Applied(..) if !trusted => self.unchecked_args(x, p),
            Type::Or(a, b, _) if self.u.bounds(a).is_some() || self.u.bounds(b).is_some() => None,
            Type::And(a, b) | Type::Or(a, b, _) => {
                self.unchecked_reason(x, a, trusted).or_else(|| self.unchecked_reason(x, b, trusted))
            }
            Type::Annotated(t, _) | Type::Rec(_, t) => self.unchecked_reason(x, t, trusted),
            Type::Refined(parent, name, info) => self.unchecked_reason(x, parent, trusted).or_else(|| {
                let refined = self.u.intern_type(Type::Refined(x, name, info));
                (!self.u.is_subtype(x, refined)).then_some("it's a refinement type".into())
            }),
            _ if self.u.is_singleton(p) => None,
            _ => self.is_hidden_local_test(x, p).then_some("it's a local class".into()),
        }
    }

    /// Why a value of type `x` cannot be tested for applied class type `p`: none if the two are
    /// provably disjoint or `x` determines `p`'s type arguments, a union `x` by each operand.
    fn unchecked_args(&mut self, x: TypeId, p: TypeId) -> Option<Cow<'static, str>> {
        let widened = self.u.widen(x);
        let x_dealiased = self.dealiased(widened);
        match *self.u.ty(x_dealiased) {
            Type::Or(a, b, _) => {
                return self.unchecked_reason(a, p, false).or_else(|| self.unchecked_reason(b, p, false));
            }
            Type::Flexible(t) => return self.unchecked_reason(t, p, false),
            _ => {}
        }
        let wild = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        let x_applied = self.with_wildcard_args(x_dealiased, wild);
        let (tycon, args) = self.u.applied(p).map(|(c, a)| (c, a.len()))?;
        let wildcards = self.u.intern_types(&vec![wild; args]);
        let p_wild = self.u.intern_type(Type::Applied(tycon, wildcards));
        if self.u.provably_disjoint(x_applied, p_wild) || self.type_args_determinable(x, p) {
            return None;
        }
        let shown = self.u.show_user(x);
        Some(format!("its type arguments can't be determined from {shown}").into())
    }

    /// `x` applied to wildcards if it is a class or type constructor with type parameters.
    fn with_wildcard_args(&mut self, x: TypeId, wild: TypeId) -> TypeId {
        let params = match self.u.sym_of(x).filter(|_| self.u.applied(x).is_none()) {
            Some(s) if self.u.is_class(s) => self.u.type_params(s).len(),
            _ => 0,
        };
        if params == 0 {
            return x;
        }
        let args = self.u.intern_types(&vec![wild; params]);
        self.u.intern_type(Type::Applied(x, args))
    }

    /// `p` with references to pattern-bound types and `@unchecked` types as wildcards (dotty's
    /// `replaceP`).
    fn replace_p(&mut self, p: TypeId) -> TypeId {
        let wild = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        self.u.map_type(p, &mut |u, t| match u.sym_ref(t) {
            Some((None, s)) if u.is_pattern_bound(s) => Some(wild),
            _ => u.annotated(t).filter(|&(_, a)| u.is_class_named(a, UNCHECKED)).map(|_| wild),
        })
    }

    /// Whether `tycon` is `Array`.
    pub fn is_array(&mut self, tycon: TypeId) -> bool {
        let array = self.defn.array(self.u).ok();
        array.is_some() && self.u.sym_of(tycon) == array
    }

    /// Whether match selector `sel` is annotated `@unchecked`, its type or the type it widens to
    /// (dotty's `checkTypePattern` testing `widenTermRefExpr`).
    pub fn is_unchecked_selector(&mut self, sel: TNodeId) -> bool {
        let tpe = self.tpd.tpe(sel);
        let widened = self.u.widen(tpe);
        self.is_unchecked(tpe) || self.is_unchecked(widened)
    }

    /// Determines whether match selector `sel` is annotated `@unchecked` itself, as `(q: @unchecked)`, so
    /// that its cases are not checked; the `@unchecked` of the type of `val q: T @unchecked` is not
    /// `q`'s, but that of a by-name parameter `x: => T @unchecked` is (dotty's `sel.tpe.hasAnnotation`).
    pub fn is_ascribed_unchecked(&mut self, sel: TNodeId) -> bool {
        let tpe = self.tpd.tpe(sel);
        let info = self.u.sym_of(tpe).map(|s| self.u.info(s));
        let value = info.and_then(|i| self.u.by_name(i));
        self.is_unchecked(value.unwrap_or(tpe))
    }

    /// Whether `p` is annotated `@unchecked`, which dotty's `replaceP` makes a wildcard.
    fn is_unchecked(&mut self, p: TypeId) -> bool {
        self.without_annotation(p, UNCHECKED) != p
    }
}
