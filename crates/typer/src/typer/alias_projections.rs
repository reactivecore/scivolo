//! Type projections `C#T` of a type alias `T`, and of a type constructor `C`.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, TName};
use tasty::{SymbolId, Type, TypeId};

/// How many aliases of the owner `expand_owner_aliases` expands at most.
const MAX_EXPANSIONS: usize = 64;

impl Typer<'_> {
    /// Reports projection `C#name` of type constructor `C`, tree `qualifier` of type `tpe`, as
    /// dotty's adaptation of `C` to a type with member `name` does.
    pub fn projection_of_constructor(&mut self, qualifier: NodeId, tpe: TypeId, name: &str) -> TNodeId {
        let found = self.u.show_user(tpe);
        self.error(qualifier, super::errors::type_mismatch(&found, &format!("?{{ {name}: ? }}")))
    }

    /// Projection `id`, `qual#name`, of type alias `sym` of `alias`: the alias seen from `qual`
    /// with the aliases of its owner it refers to expanded, dealiased, its class its symbol;
    /// `qual#name` itself if it refers to `this`; refused if it refers to another member of
    /// `sym`'s owner.
    pub fn alias_projection(
        &mut self,
        id: NodeId,
        (qual, name): (TNodeId, TName),
        sym: SymbolId,
        alias: TypeId,
    ) -> TNodeId {
        let owner = self.u.symbol(sym).owner;
        let seen = match self.refers_to_this(alias) {
            true => alias,
            false => {
                let pre = self.tpd.tpe(qual);
                let info = self.u.member_info(pre, sym);
                self.u.type_alias(info).unwrap_or(alias)
            }
        };
        let span = self.ast.span(id);
        let Some(alias) = self.expand_owner_aliases(seen, owner) else {
            if self.refers_to_member_of(seen, owner) {
                return self.unsupported(id, "projection of a type alias referring to its owner");
            }
            let pre = self.tpd.tpe(qual);
            let tpe = self.u.intern_type(Type::Sym(Some(pre), sym));
            return self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), Some(sym));
        };
        let tpe = self.u.dealias(alias);
        let class = self.u.sym_of(tpe);
        self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), class)
    }

    /// Why selecting a member of `qual` is outside the subset: its type applies an annotated type
    /// constructor, as `(F @uncheckedVariance)[Int]`, or an alias member that dotty reduces.
    pub fn unreduced_qualifier(&mut self, qual: TNodeId) -> Option<&'static str> {
        let tpe = self.u.widen(self.tpd.tpe(qual));
        if self.u.applied(tpe).is_some_and(|(c, _)| matches!(self.u.ty(c), Type::Annotated(..))) {
            return Some("member of an annotated type constructor applied");
        }
        let alias = self.applies_unreduced_alias_member(tpe);
        alias.then_some("member of a type applying an alias member of a skolem or class type")
    }

    /// Whether `t` applies a type alias member of a class seen from a skolem or an applied class
    /// type, as `C[Int]#Alias[String]`, which dotty reduces to the alias's right-hand side.
    fn applies_unreduced_alias_member(&mut self, t: TypeId) -> bool {
        let mut found = false;
        self.u.map_type(t, &mut |u, part| {
            let (tycon, _) = u.applied(part)?;
            let Type::Sym(Some(pre), s) = *u.ty(tycon) else { return None };
            let member = !u.is_class(s) && u.symbol(s).owner.is_some_and(|o| u.is_class(o));
            if !member || !matches!(u.ty(pre), Type::Skolem(..) | Type::Applied(..)) {
                return None;
            }
            let name = u.symbol(s).name.clone();
            let pre = u.widen(pre);
            let overriding =
                u.class_symbol(pre).map(|c| u.member_where(c, name.as_str(), |u, m| u.is_type_symbol(m)));
            found |= overriding.unwrap_or_default().into_iter().any(|m| u.alias_of(m).is_some());
            None
        });
        found
    }

    /// Whether `t` refers to the `this` of a class other than to select a type parameter.
    fn refers_to_this(&mut self, t: TypeId) -> bool {
        let mut this = false;
        self.u.map_type(t, &mut |u, part| match *u.ty(part) {
            Type::Sym(Some(_), s) if u.symbol(s).kind == tasty::Kind::TypeParam => Some(part),
            Type::This(c) => {
                this |= !matches!(u.ty(c), Type::Package(_));
                None
            }
            _ => None,
        });
        this
    }

    /// Whether `t` refers to a member of `owner`.
    fn refers_to_member_of(&mut self, t: TypeId, owner: Option<SymbolId>) -> bool {
        let mut found = false;
        self.u.map_type(t, &mut |u, part| {
            found |= u.sym_of(part).is_some_and(|s| u.symbol(s).owner == owner);
            None
        });
        found
    }

    /// `t` with each type alias of class `owner` it refers to replaced by its alias; `None` if it
    /// refers to `this` or to another member of `owner`.
    fn expand_owner_aliases(&mut self, mut t: TypeId, owner: Option<SymbolId>) -> Option<TypeId> {
        for _ in 0..MAX_EXPANSIONS {
            let (mut this, mut member) = (false, None);
            self.u.map_type(t, &mut |u, part| {
                match *u.ty(part) {
                    Type::This(c) => this |= !matches!(u.ty(c), Type::Package(_)),
                    Type::Sym(_, s) if u.symbol(s).owner == owner => member = member.or(Some(s)),
                    _ => {}
                }
                None
            });
            let Some(member) = member else { return (!this).then_some(t) };
            self.complete(member);
            let alias = self.u.alias_of(member)?;
            t = self.u.map_type(t, &mut |u, part| (u.sym_of(part) == Some(member)).then_some(alias));
        }
        None
    }
}
