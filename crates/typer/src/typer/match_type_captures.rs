// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The type variables a match type case binds: their bounds (dotty's `mapPatternBounds`) and
//! definitions.

use super::Typer;
use crate::ctx::{Ctx, LevelId};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags::CASE;
use syntax::ast::{Attrs, NodeId, TName, Tree};
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Defines type variable `name` of a match type case, unbounded, entered in `level` if given.
    pub fn capture_symbol(&mut self, name: &str, ctx: Ctx, level: Option<LevelId>) -> SymbolId {
        let sym = self.syms.define(self.u, self.names, name, Kind::Type, ctx.owner, CASE);
        let bounds = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        self.u.set_info(sym, bounds);
        if let Some(level) = level {
            self.levels.enter(level, name, sym);
        }
        sym
    }

    /// Collects the names of the type variables pattern `pat` binds: its lower-case type
    /// identifiers that are type arguments, as in `Ref[t]`, `t *: ts` or `(t, u)`, not a bare
    /// `t`, a backquoted `` `t` `` or the alias `t` of `Key { type P = t }` (dotty's `typedAppliedTypeTree` in pattern
    /// mode); a repeated one is reported.
    pub fn type_variables(&mut self, pat: NodeId) -> Vec<String> {
        let mut names = Vec::new();
        for i in self.type_argument_idents(pat) {
            let Tree::Ident { name } = *self.ast.tree(i) else { continue };
            let text = self.text(name.name).to_owned();
            if !text.starts_with(|c: char| c.is_lowercase()) {
                continue;
            }
            if names.contains(&text) {
                self.error_at(self.ast.span(i), super::errors::duplicate_bind(&text));
            } else {
                names.push(text);
            }
        }
        names
    }

    /// Collects the type identifiers under `pat` that are arguments of an applied, infix,
    /// function or tuple type and not backquoted, in source order.
    fn type_argument_idents(&self, pat: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.ast.for_each_tree(pat, &mut |n| {
            let args = match *self.ast.tree(n) {
                Tree::AppliedTypeTree { args, .. } | Tree::Tuple { trees: args } => {
                    self.ast.items(args).to_vec()
                }
                Tree::Function { args, body, .. } => [self.ast.items(args), &[body]].concat(),
                Tree::InfixOp { left, right, .. } => vec![left, right],
                _ => Vec::new(),
            };
            let idents = args.into_iter().filter(|&a| {
                matches!(self.ast.tree(a), Tree::Ident { name } if name.is_type)
                    && !self.ast.attrs(a).contains(Attrs::BACKQUOTED)
            });
            out.extend(idents);
            true
        });
        out.sort_by_key(|&i| self.ast.span(i).start());
        out
    }

    /// Gives each of `captures` that is an argument of a class type in `pat` the bounds of the
    /// class's type parameter.
    pub fn bound_captures(&mut self, pat: TypeId, captures: &[SymbolId]) {
        let mut at = Vec::new();
        self.u.map_type(pat, &mut |u, part| {
            if let Some((tycon, args)) = u.applied(part)
                && let Some(c) = u.sym_of(tycon)
                && matches!(u.symbol(c).kind, Kind::Class | Kind::Type)
            {
                for (i, &a) in args.iter().enumerate() {
                    if let Some(s) = u.sym_of(a)
                        && captures.contains(&s)
                    {
                        at.push((s, c, i));
                    }
                }
            }
            None
        });
        let unbounded = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        for (s, c, i) in at {
            let params = self.u.type_params(c);
            let info = self.u.info(s);
            if info != unbounded {
                continue;
            }
            let bounds = match params.is_empty() {
                true => self.lambda_param_bounds(c, i).unwrap_or(info),
                false => self.with_param_bounds(info, params.get(i).copied(), &params),
            };
            self.u.set_info(s, bounds);
        }
    }

    /// Makes each reference to one of `captures` in pattern type tree `tree` the type variable's
    /// definition, `t @ _` bounded as the variable.
    pub fn bind_captures(&mut self, tree: TNodeId, captures: &[SymbolId]) {
        let node = self.tpd.get(tree);
        if let (&T::Ident { name }, Some(sym)) = (&node.tree, node.sym)
            && captures.contains(&sym)
        {
            let (span, bounds) = (node.span, self.u.info(sym));
            let wildcard = TName { name: self.name(nme::WILDCARD), is_type: false };
            let body = self.tpd.node(T::Ident { name: wildcard }, span, Some(bounds), None);
            let node = self.tpd.get_mut(tree);
            (node.tree, node.tpe) = (T::Bind { name, body }, Some(bounds));
            return;
        }
        for c in self.tpd.children(tree).into_iter().collect::<Vec<_>>() {
            self.bind_captures(c, captures);
        }
    }

    /// Determines the bounds of a pattern variable as the `i`th argument of `tycon`, not a class:
    /// those of the parameter of the type lambda `tycon` stands for if they are of a higher kind
    /// and refer to no parameter (dotty's `tparamBounds`), else none.
    pub fn pattern_var_bounds(&mut self, tycon: TypeId, i: usize) -> TypeId {
        match self.higher_kinded_param_bounds(tycon, i) {
            Some(bounds) => bounds,
            None => self.u.intern_type(Type::Bounds(NOTHING, ANY)),
        }
    }

    fn higher_kinded_param_bounds(&mut self, tycon: TypeId, i: usize) -> Option<TypeId> {
        let c = self.u.sym_of(tycon).filter(|&c| self.u.symbol(c).kind == Kind::Type)?;
        let bounds = self.lambda_param_bounds(c, i)?;
        let (_, hi) = self.u.bounds(bounds)?;
        self.u.lambda(hi).is_some().then_some(bounds)
    }

    /// Determines the bounds of the `i`th parameter of the type lambda abstract type `c` stands
    /// for, if they refer to no parameter.
    pub fn lambda_param_bounds(&mut self, c: SymbolId, i: usize) -> Option<TypeId> {
        let info = self.u.info(c);
        let lambda = self.u.bounds(info).map_or(info, |(_, hi)| hi);
        let bounds = self.u.lambda(lambda)?.params.get(i)?.1;
        let mut dependent = false;
        self.u.map_type(bounds, &mut |u, t| {
            dependent |= u.param_ref(t).is_some();
            None
        });
        (!dependent && self.u.bounds(bounds).is_some()).then_some(bounds)
    }
}
