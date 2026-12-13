//! Completion of the unit's type members that types name or that prefixes' classes override.

use super::Typer;
use crate::symbols::Completion;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Completes the unit's type members not yet completed that `a` or `b`, also widened, refer to
    /// by name, as library types do, or by symbol on a prefix, as `C.this.T` for `C`'s
    /// `type T = D` declared after the reference, or select from a prefix whose class overrides
    /// them, as `p.T` for `p: C` and `C`'s `type T = D`, or that a refinement of `b`, also
    /// dealiased, names in the class of `a`, as `type E = Int` of `C` against
    /// `Self { type E = Int }`; whether there were any.
    pub fn complete_named_type_members(&mut self, a: TypeId, b: TypeId) -> bool {
        let (mut named, mut refined) = (Vec::new(), Vec::new());
        let (wa, wb) = (self.u.widen(a), self.u.widen(b));
        let db = self.u.dealias(wb);
        for t in [a, b, wa, wb, db] {
            self.u.for_each_part(t, &mut |u, part| match *u.ty(part) {
                Type::TypeRef(..) | Type::Sym(Some(_), _) => named.push(part),
                Type::Refined(_, name, _) if [b, wb, db].contains(&t) => refined.push(name),
                _ => {}
            });
        }
        let mut members = Vec::new();
        for part in named {
            let s = match *self.u.ty(part) {
                Type::Sym(Some(prefix), s) => self.overriding_type_member(prefix, s).or(Some(s)),
                _ => self.u.resolve_ref(part),
            };
            members.extend(s);
        }
        if let Some(class) = self.u.class_symbol(wa) {
            for name in refined {
                members.extend(self.u.member_where(class, name, |u, m| u.symbol(m).kind == Kind::Type));
            }
        }

        let mut any = false;
        for s in members {
            if self.u.symbol(s).kind == Kind::Type
                && matches!(self.syms.completions.get(&s), Some(Completion::Pending { .. }))
            {
                self.complete(s);
                any = true;
            }
        }
        any
    }

    /// The type member named as type member `s` of the class of `prefix`'s underlying type, if
    /// other than `s`.
    fn overriding_type_member(&mut self, prefix: TypeId, s: SymbolId) -> Option<SymbolId> {
        if self.u.symbol(s).kind != Kind::Type {
            return None;
        }
        let widened = self.u.widen(prefix);
        let class = self.u.class_symbol(widened)?;
        let name = self.u.symbol(s).name.clone();
        let found = self.u.member_where(class, &name, |u, m| u.symbol(m).kind == Kind::Type);
        found.first().copied().filter(|&m| m != s)
    }

    /// Completes the type members by which the class of `t`'s prefix overrides the type member
    /// `t` refers to, as `type ThisTree[+T] = DefDef[T]` for `d.ThisTree` of a `d: DefDef[T]`.
    pub fn complete_overriders(&mut self, t: TypeId) {
        let Type::Sym(Some(prefix), s) = *self.u.ty(t) else { return };
        if self.u.is_type_symbol(s) {
            for (m, _) in self.u.overriders(prefix, s) {
                self.complete(m);
            }
        }
    }
}
