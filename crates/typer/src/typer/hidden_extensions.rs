// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The warning on an extension method that a member of its receiver's class hides.

use super::Typer;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message};
use tasty::tags::{EXTENSION, OPAQUE, PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};
use tasty::{Binder, Kind, SymbolId, Type, TypeId};

/// How many aliases and bounds `receiver_symbol` follows.
const MAX_RECEIVER_DEPTH: u32 = 16;

/// The type parameters of an extension method: their binder and bounds.
struct TypeParams {
    binder: Option<Binder>,
    bounds: Vec<TypeId>,
}

impl Typer<'_> {
    /// Warns at `span`, the definition of extension method `sym`, if it overrides nothing and the
    /// class of its receiver, or the upper bound of an opaque receiver if that is no opaque type,
    /// has a public member of its name that hides it (E194): any such member if the extension
    /// takes no parameters after the receiver; else one whose first parameters the extension's
    /// first explicit ones conform to, opaque where they are, or one with a leading `using`
    /// clause where the extension has none, as `extension (c: C) def equals(that: Any)` (dotty's
    /// `checkExtensionMethods`). A receiver of an object's type is its module class's; one of another
    /// type, as an intersection, is not checked.
    pub fn check_hidden_extension(&mut self, sym: SymbolId, span: Span) {
        let s = self.u.symbol(sym);
        if s.kind != Kind::Def
            || !s.flags.has(EXTENSION)
            || !span.exists()
            || !self.overridden(sym).is_empty()
        {
            return;
        }
        let info = self.u.info(sym);
        let params = match self.u.poly(info) {
            Some(p) => TypeParams { binder: Some(p.binder), bounds: p.param_types() },
            None => TypeParams { binder: None, bounds: Vec::new() },
        };
        let explicit = self.explicit(info);
        let Some((receiver, rest)) =
            self.u.method(explicit).and_then(|m| Some((*m.params.first()?, m.result)))
        else {
            return;
        };
        let Some(shown) = self.receiver_symbol(receiver.1, &params, 0) else { return };
        let Some(target) = self.hiding_class(shown) else { return };

        let name = self.u.symbol(sym).name.to_string();
        let site = crate::defn::type_ref(self.u, target);
        let members = self.non_private_members(site, &name);
        let hidden = members.into_iter().any(|m| self.is_public_term(m) && self.member_hides(m, rest));
        if hidden {
            let receiver = &self.u.symbol(shown).name;
            let text = format!(
                "Extension method {name} will never be selected from type {receiver}\nbecause {receiver} already \
                 has a member with the same name and compatible parameter types."
            );
            let msg = Message::of_kind(ErrorMessageId::ExtensionNullifiedByMember, "Potential Issue", text);
            self.diags.warning_at(span.start(), span.end(), span.point(), msg);
        }
    }

    /// `t` without its type parameters and its leading implicit clauses (dotty's `stripImplicit`
    /// of `stripPoly`).
    fn explicit(&mut self, t: TypeId) -> TypeId {
        let mut t = self.u.strip_poly(t);
        while let Type::Method { implicit: true, result, .. } = *self.u.ty(t) {
            t = result;
        }
        t
    }

    /// The symbol of type `t`, singleton types widened, aliases but opaque ones followed, an
    /// extension's type parameter by its upper bound: a class, an opaque type, or an abstract type
    /// (dotty's `typeSymbol` of `dealiasKeepOpaques`).
    fn receiver_symbol(&mut self, t: TypeId, params: &TypeParams, depth: u32) -> Option<SymbolId> {
        if depth > MAX_RECEIVER_DEPTH {
            return None;
        }
        if let Some(wide) = self.u.widen_once(t) {
            return self.receiver_symbol(wide, params, depth + 1);
        }
        let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
        match *self.u.ty(tycon) {
            Type::Param(b, i) => {
                let bound = *params.bounds.get(i as usize).filter(|_| Some(b) == params.binder)?;
                let hi = self.u.bounds(bound).map_or(bound, |(_, hi)| hi);
                return self.receiver_symbol(hi, params, depth + 1);
            }
            Type::Lambda { result, .. } => return self.receiver_symbol(result, params, depth + 1),
            _ => {}
        }
        let s = self.referenced(tycon)?;
        let (kind, opaque) = (self.u.symbol(s).kind, self.u.symbol(s).flags.has(OPAQUE));
        if kind == Kind::Class || kind == Kind::Type && opaque {
            return Some(s);
        }
        if let Some(alias) = self.u.alias_of(s) {
            return self.receiver_symbol(alias, params, depth + 1);
        }
        let info = self.u.info(s);
        let abstract_type = matches!(self.u.ty(info), Type::Bounds(..));
        (abstract_type && matches!(kind, Kind::Type | Kind::TypeParam)).then_some(s)
    }

    /// The class whose members may hide an extension of receiver `s`: `s` if it is a class, the
    /// class of the upper bound of an abstract type, or of an opaque type unless that is opaque.
    fn hiding_class(&mut self, s: SymbolId) -> Option<SymbolId> {
        if self.u.is_class(s) {
            return Some(s);
        }
        let info = self.u.info(s);
        let hi = match self.u.bounds(info) {
            Some((_, hi)) => hi,
            None if self.u.symbol(s).flags.has(OPAQUE) => self.u.opaque_bounds(s)?.1,
            None => return None,
        };
        let no_params = TypeParams { binder: None, bounds: Vec::new() };
        let c = self.receiver_symbol(hi, &no_params, 0)?;
        self.u.is_class(c).then_some(c)
    }

    /// Whether `m` is a term member neither private nor protected.
    fn is_public_term(&self, m: SymbolId) -> bool {
        let s = self.u.symbol(m);
        let hidden =
            [PRIVATE, PROTECTED, PRIVATEqualified, PROTECTEDqualified].into_iter().any(|f| s.flags.has(f));
        s.kind.is_term() && !hidden
    }

    /// Whether member `m` hides an extension whose type after the receiver clause is `rest`
    /// (dotty's `memberHidesMethod`).
    fn member_hides(&mut self, m: SymbolId, rest: TypeId) -> bool {
        let rest_params = self.u.strip_poly(rest);
        let Some(rest_implicit) = self.u.method(rest_params).map(|r| r.implicit) else { return true };
        let member = self.u.info(m);
        let member = self.u.strip_poly(member);
        let member_implicit = self.u.method(member).is_some_and(|b| b.implicit);
        let own = if member_implicit { rest_params } else { self.explicit(rest) };
        let own = self.u.method(own).map(|b| b.param_types()).unwrap_or_default();
        let theirs = self.u.method(member).map(|b| b.param_types()).unwrap_or_default();
        let correspond = own.len() == theirs.len()
            && own.into_iter().zip(theirs).all(|(x, m)| {
                self.is_opaque_ref(x) == self.is_opaque_ref(m) && self.types().frozen_conforms(x, m)
            });
        member_implicit && !rest_implicit || correspond
    }
}
