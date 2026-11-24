// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The type variables a match type case binds: their bounds (dotty's `mapPatternBounds`) and
//! definitions.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::TName;
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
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

    /// The bounds of the `i`th parameter of the type lambda abstract type `c` stands for, if they
    /// refer to no parameter.
    fn lambda_param_bounds(&mut self, c: SymbolId, i: usize) -> Option<TypeId> {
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
