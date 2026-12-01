//! The origins of an annotated type in a member selected from a value of an applied type: the
//! type argument trees of the value's type tree that the member's type takes.

use super::type_args::merge;
use super::{AnnotationOrigins, Found, Query};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{SymbolId, Type, TypeId, Universe};

impl AnnotationOrigins {
    /// The tree selection `select` of a member from `qualifier` gives `q.annotated`: the member's
    /// type tree's, else the qualifier's, of several the one the type arguments the member's type
    /// takes give.
    pub fn of_select(&self, q: &Query, select: TNodeId, qualifier: TNodeId, hops: usize) -> Found {
        let member = q.tpd.sym(select);
        if let Some(found) = member.and_then(|s| self.tpts.get(&s)).and_then(|&tpt| self.of_tpt(q, tpt, hops))
        {
            return Some(found);
        }

        let hops = hops.checked_sub(1)?;
        let found = self.of_rhs(q, qualifier, hops);
        if found != Some(None) {
            return found;
        }
        let from_args = member.and_then(|m| self.of_member_args(q, m, qualifier, hops));
        from_args.filter(Option::is_some).or(found)
    }

    /// The tree the type argument trees of `qualifier`'s type tree `C[..]` give `q.annotated`,
    /// those of the type parameters of `C` that the type of `C`'s member `member` names (dotty's
    /// `asSeenFrom` puts the argument types in their place), `Some(None)` if several; `None` if
    /// `qualifier` is no reference with such a type tree or the member's type is of another form.
    fn of_member_args(&self, q: &Query, member: SymbolId, qualifier: TNodeId, hops: usize) -> Found {
        let (u, tpd) = (q.u, q.tpd);
        if !matches!(tpd.tree(qualifier), T::Ident { .. }) {
            return None;
        }
        let tpt = *self.tpts.get(&tpd.sym(qualifier)?)?;
        let T::AppliedTypeTree { tpt: tycon, args } = *tpd.tree(tpt) else { return None };
        let class = u.sym_of(tpd.get(tycon).tpe?)?;
        if u.symbol(member).owner != Some(class) {
            return None;
        }

        let params = u.type_params(class);
        let mut named = Vec::new();
        named_params(u, u.known_info(member)?, &params, &mut named)?;
        let args = tpd.items(args);
        named.iter().filter_map(|&i| args.get(i)).map(|&a| self.of_tpt(q, a, hops)).fold(None, merge)
    }
}

/// Pushes the indices of the type parameters among `params` that type `t` names onto `out`;
/// `None` if `t` has a part other than a reference, type application, intersection, union,
/// annotated, by-name or constant type.
fn named_params(u: &Universe, t: TypeId, params: &[SymbolId], out: &mut Vec<usize>) -> Option<()> {
    if let Some(i) = u.sym_of(t).and_then(|s| params.iter().position(|&p| p == s)) {
        if !out.contains(&i) {
            out.push(i);
        }
        return Some(());
    }
    match *u.ty(t) {
        Type::Applied(tycon, args) => {
            named_params(u, tycon, params, out)?;
            u.types_of(args).iter().try_for_each(|&a| named_params(u, a, params, out))
        }
        Type::And(a, b) | Type::Or(a, b, _) => {
            named_params(u, a, params, out)?;
            named_params(u, b, params, out)
        }
        Type::Annotated(p, _) | Type::Flexible(p) => named_params(u, p, params, out),
        Type::Sym(prefix, _) => prefix.map_or(Some(()), |p| named_params(u, p, params, out)),
        Type::TypeRef(prefix, _) | Type::TermRef(prefix, _) => named_params(u, prefix, params, out),
        Type::This(_) | Type::Package(_) | Type::PackageName(_) | Type::Constant(..) | Type::Str(_) => {
            Some(())
        }
        _ => named_params(u, u.by_name(t)?, params, out),
    }
}
