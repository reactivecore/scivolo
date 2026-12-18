//! Type projections `C#T` of a type alias `T`, and of a type constructor `C`.

use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, TName};
use tasty::{Kind, SymbolId, Type, TypeId};

/// How many aliases of the owner `expand_owner_aliases` expands at most.
const MAX_EXPANSIONS: usize = 64;

impl Typer<'_> {
    /// Types selection `id` of member `sym` named `name` from type tree `qual` (source tree
    /// `qualifier`) of type `pre` as a projection `C#name`: reports it if `C` is a type
    /// constructor, types it as the alias if `sym` is a type alias, refuses an alias selecting a
    /// term of `this`; `None` if `qual` is no type or `this`, or `sym` is no type alias.
    pub fn typed_projection(
        &mut self,
        id: NodeId,
        (qualifier, qual): (NodeId, TNodeId),
        pre: TypeId,
        (sym, name): (SymbolId, TName),
    ) -> Option<TNodeId> {
        let this = matches!(self.tpd.tree(qual), T::This { .. });
        let projection = !this && self.tpd.sym(qual).is_some_and(|q| self.u.is_type_symbol(q))
            || matches!(self.tpd.tree(qual), T::AppliedTypeTree { .. });
        if !projection {
            return None;
        }
        if self.type_arity(pre) > 0 {
            let text = self.text(name.name).to_owned();
            return Some(self.projection_of_constructor(qualifier, pre, &text));
        }
        if self.u.symbol(sym).kind != Kind::Type {
            return None;
        }

        self.complete(sym);
        if let Some(what) = self.unapproximated_projection(pre, sym) {
            return Some(self.unsupported(id, what));
        }
        let info = self.u.info(sym);
        let alias = match self.u.ty(info) {
            Type::Lambda { .. } => self.u.alias_of(sym)?,
            _ => self.u.type_alias(info)?,
        };
        Some(self.alias_projection(id, (qual, name), sym, alias))
    }

    /// Reports projection `C#name` of type constructor `C`, tree `qualifier` of type `tpe`, as
    /// dotty's adaptation of `C` to a type with member `name` does.
    fn projection_of_constructor(&mut self, qualifier: NodeId, tpe: TypeId, name: &str) -> TNodeId {
        let found = self.u.show_user(tpe);
        self.error(qualifier, super::errors::type_mismatch(&found, &format!("?{{ {name}: ? }}")))
    }

    /// Projection `id`, `qual#name`, of type alias `sym` of `alias`: the alias seen from `qual`
    /// with the aliases of its owner it refers to expanded, dealiased, its class its symbol;
    /// `qual#name` itself if seen from `qual` it has bounds (`type T = C` of a class `C` of the
    /// owner) or it refers to `this`; if it refers to another member of `sym`'s owner, refused, a
    /// parameterized alias left as `qual#name`.
    fn alias_projection(
        &mut self,
        id: NodeId,
        (qual, name): (TNodeId, TName),
        sym: SymbolId,
        alias: TypeId,
    ) -> TNodeId {
        let owner = self.u.symbol(sym).owner;
        let span = self.ast.span(id);
        let pre = self.tpd.tpe(qual);
        let info = self.u.member_info(pre, sym);
        let bounds = self.u.lambda_bounds(info);
        if self.u.bounds(bounds).is_some() {
            let tpe = self.u.intern_type(Type::Sym(Some(pre), sym));
            return self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), Some(sym));
        }
        let lambda = matches!(self.u.ty(info), Type::Lambda { .. });
        let seen = match (self.refers_to_this(alias), lambda) {
            (true, _) => alias,
            (false, true) => info,
            (false, false) => self.u.type_alias(info).unwrap_or(alias),
        };
        let Some(alias) = self.expand_owner_aliases(seen, owner) else {
            if !lambda && self.refers_to_member_of(seen, owner) {
                return self.unsupported(id, "projection of a type alias referring to its owner");
            }
            let tpe = self.u.intern_type(Type::Sym(Some(pre), sym));
            return self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), Some(sym));
        };
        let tpe = self.u.dealias(alias);
        let class = self.u.sym_of(tpe);
        self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), class)
    }

    /// Why selecting a member of `qual` is outside the subset: its type applies an annotated type
    /// constructor, as `(F @uncheckedVariance)[Int]`, or an alias member of a class type whose
    /// right-hand side selects a term of that class type, as `Cons[Long, Empty]#Append[X]` with
    /// `type Append[X] = Cons[A, tail.Append[X]]`.
    pub fn unreduced_qualifier(&mut self, qual: TNodeId) -> Option<Refusal> {
        let tpe = self.u.widen(self.tpd.tpe(qual));
        let tycon = self.u.applied(tpe).map(|(c, _)| c);
        if tycon.is_some_and(|c| matches!(self.u.ty(c), Type::Annotated(..))) {
            return Some("member of an annotated type constructor applied".into());
        }
        let unreduced = self.applies_alias_selecting_term(tpe);
        unreduced.then_some("member of a type applying an alias member of a skolem or class type".into())
    }

    /// Whether `t` applies an alias member of a class type that `simplify` leaves unreduced
    /// (`selects_term_of_class_type`).
    fn applies_alias_selecting_term(&mut self, t: TypeId) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            let Some((tycon, _)) = u.applied(part) else { return false };
            let Type::Sym(Some(_), s) = *u.ty(tycon) else { return false };
            if u.symbol(s).kind != tasty::Kind::Type {
                return false;
            }
            let Some(alias) = u.referenced_alias(tycon) else { return false };
            super::simplify::selects_term_of_class_type(u, alias)
        })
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

    /// Why projection `pre#sym` is outside the subset: `pre` is no path and the alias `sym` selects
    /// a term of `this`, as `Single[Long]#Append` with `type Append[X] = Cons[A, tail.Append[X]]`,
    /// which dotty expands through a range for that term.
    pub fn unapproximated_projection(&mut self, pre: TypeId, sym: SymbolId) -> Option<Refusal> {
        let alias = self.u.alias_of(sym).filter(|_| self.u.widen_once(pre).is_none())?;
        let owner = self.u.symbol(sym).owner?;
        self.selects_term_of_this(alias, owner)
            .then_some("projection of an alias selecting a term of this on a type".into())
    }

    /// Whether `t` selects a term on the `this` of class `owner`, as `Cons.this.tail`.
    fn selects_term_of_this(&mut self, t: TypeId, owner: SymbolId) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            let Type::Sym(Some(p), s) = *u.ty(part) else { return false };
            let Type::This(c) = *u.ty(p) else { return false };
            u.class_symbol(c) == Some(owner) && u.symbol(s).kind.is_term()
        })
    }

    /// Whether `t` refers to a member of `owner`.
    fn refers_to_member_of(&self, t: TypeId, owner: Option<SymbolId>) -> bool {
        self.u.any_part(t, &mut |u, part| u.sym_of(part).is_some_and(|s| u.symbol(s).owner == owner))
    }

    /// `t` with each type alias of class `owner` it refers to replaced by its alias; `None` if it
    /// refers to `this` or to another member of `owner`.
    fn expand_owner_aliases(&mut self, mut t: TypeId, owner: Option<SymbolId>) -> Option<TypeId> {
        for _ in 0..MAX_EXPANSIONS {
            let (mut this, mut member) = (false, None);
            self.u.any_part(t, &mut |u, part| match *u.ty(part) {
                Type::This(c) => {
                    this |= !matches!(u.ty(c), Type::Package(_));
                    false
                }
                Type::Sym(_, s) if u.symbol(s).owner == owner => {
                    member = Some(s);
                    true
                }
                _ => false,
            });
            let Some(member) = member else { return (!this).then_some(t) };
            self.complete(member);
            let alias = self.u.alias_of(member)?;
            t = self.u.map_type(t, &mut |u, part| (u.sym_of(part) == Some(member)).then_some(alias));
        }
        None
    }
}
