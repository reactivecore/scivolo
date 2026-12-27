//! The types a typed pattern can test for.

use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::Span;
use syntax::source::Offset;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports type application `t` if it is `x.isInstanceOf[T]` with `Singleton`,
    /// `Null` or `Nothing` in `T` (see `untestable_class`), and warns if `x` cannot be tested for
    /// `T` at runtime (see `warn_unchecked_type_test`), as erasure does.
    /// A test in code from another source is reported at `call`, the outermost inline call around
    /// it in the unit, or unpositioned (dotty's `SourcePosition.nonInlined`), an error always there.
    pub fn check_type_test_call(&mut self, t: TNodeId, call: Span) {
        let T::TypeApply { fun, args } = *self.tpd.tree(t) else { return };
        let any = self.u.defn().any;
        let is_test = self.tpd.sym(fun).is_some_and(|f| {
            let s = self.u.symbol(f);
            s.name == nme::IS_INSTANCE_OF && s.owner == Some(any)
        });
        let [arg] = self.tpd.items(args)[..] else { return };
        if !is_test {
            return;
        }
        let tested = self.tpd.tpe(arg);
        if let T::Select { qualifier, .. } = *self.tpd.tree(fun)
            && !self.is_unchecked_selector(qualifier)
        {
            let x = self.tpd.tpe(qualifier);
            let at = in_unit(self.tpd.span(qualifier), call);
            self.warn_unchecked_type_test(Pt::Type(x), (tested, false), at);
        }
        if let Some(c) = self.untestable_class(tested) {
            let at = if call.exists() { call } else { in_unit(self.tpd.span(t), call) };
            match at {
                span if span.exists() => self.report_untestable(c, (span.start(), span.end(), span.point())),
                _ => self.late.erasure.error_unpositioned(self.untestable_message(c)),
            }
        }
    }

    /// Reports a typed pattern's test for `tpe` at `at` if `tpe` has `Singleton`, `Null` or
    /// `Nothing` (see `untestable_class`), outside inline matches, inline methods and quotes of
    /// context `ctx`; tells whether it did.
    pub fn check_untestable_pattern(&mut self, tpe: TypeId, at: Offset, ctx: Ctx) -> bool {
        if ctx.mode.is(Mode::INLINE_CASE) || ctx.staging > 0 || self.enclosing_inline(ctx.owner).is_some() {
            return false;
        }
        let Some(c) = self.untestable_class(tpe) else { return false };
        self.report_untestable(c, (at, at, at));
        true
    }

    /// Reports class `c` used in a runtime type test at `(start, end, point)`.
    pub fn report_untestable(&mut self, c: SymbolId, (start, end, point): (Offset, Offset, Offset)) {
        let msg = self.untestable_message(c);
        self.late.erasure.error_at(start, end, point, msg);
    }

    fn untestable_message(&self, c: SymbolId) -> String {
        format!("{} cannot be used in runtime type tests", self.syms.described(self.u, c))
    }

    /// Whether `t` is a class type, possibly applied, without wildcard arguments.
    pub fn is_checkable_class_type(&mut self, t: TypeId) -> bool {
        self.is_class_type(t, false)
    }

    /// Whether a typed pattern can test for `t`: a class, singleton, or their union or intersection.
    pub fn is_testable_type(&mut self, t: TypeId) -> bool {
        let t = self.dealiased(t);
        match *self.u.ty(t) {
            Type::And(a, b) | Type::Or(a, b, _) => self.is_testable_type(a) && self.is_testable_type(b),
            Type::TermRef(..) | Type::This(_) | Type::Constant(..) | Type::Str(_) => true,
            Type::Sym(_, s) if !self.u.symbol(s).kind.is_type() => true,
            _ => self.is_class_type(t, true),
        }
    }

    /// Whether `t` is a class type, possibly applied, with wildcard arguments if `wildcards`.
    pub fn is_class_type(&mut self, t: TypeId, wildcards: bool) -> bool {
        let t = self.dealiased(t);
        let (tycon, args) = self.u.applied(t).map_or((t, Vec::new()), |(tc, args)| (tc, args.to_vec()));
        let sym = match *self.u.ty(tycon) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, name) => self.u.resolve(p, name, true),
            _ => None,
        };
        let class = sym.is_some_and(|s| self.u.symbol(s).kind == Kind::Class);
        class && (wildcards || args.iter().all(|&a| self.u.bounds(a).is_none()))
    }

    /// Finds `Nothing`, `Null` or `Singleton` in a type test for `t`, which erasure rejects, as
    /// `Singleton` in `case s: (String & Singleton)` (dotty's `untestableClasses` in
    /// `TypeTestsCasts.transformTypeTest`): in an operand of a union or intersection, not in a
    /// singleton type, nor behind an abstract type.
    pub fn untestable_class(&mut self, t: TypeId) -> Option<SymbolId> {
        let t = self.dealiased(t);
        match *self.u.ty(t) {
            Type::Or(a, b, _) | Type::And(a, b) => {
                self.untestable_class(a).or_else(|| self.untestable_class(b))
            }
            Type::Refined(parent, ..) | Type::Rec(_, parent) => self.untestable_class(parent),
            Type::Sym(..) | Type::TypeRef(..) => {
                let c = self.referenced(t).filter(|&s| self.u.symbol(s).kind == Kind::Class)?;
                let b = self.u.defn();
                [b.nothing, b.null, b.singleton].contains(&c).then_some(c)
            }
            _ => None,
        }
    }
}

/// `at`, or `call` where `at` is in another source than the unit.
pub fn in_unit(at: Span, call: Span) -> Span {
    let at = at.without_inlined_call();
    if at.is_in_other_source() { call } else { at }
}
