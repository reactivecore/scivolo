// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The kinds of type arguments: type constructors where higher-kinded parameters are, class
//! constructors eta-expanded (dotty's `adaptType`).

use super::param_kinds::ParamKind;
use super::{Refusal, Typer};
use crate::symbols::Completion;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports each of `args`, of types `types`, that has another kind than its parameter of type
    /// constructor `tycon`, as `Array` in `Array[Array]`, `Int` in `Functor[Int]` or `[X] =>> List`
    /// in `H[[X] =>> List]` of `class H[F[G[_]]]`, and gives it the error type, also in `types`: the
    /// type applied stays a `Functor` of an erroneous argument (dotty's `preCheckKind`). Accepts
    /// `Nothing`, any-kinded types and wildcards.
    pub fn report_wrong_kinds(&mut self, tycon: TypeId, args: &[TNodeId], types: &mut [TypeId]) {
        if matches!(self.u.ty(tycon), Type::Annotated(..)) {
            return;
        }
        for (i, (&arg, tpe)) in args.iter().zip(types).enumerate() {
            let t = *tpe;
            let ParamKind::Arity(expected) = self.param_kind(tycon, i) else { continue };
            let any_kinded = self.u.class_symbol(t) == Some(self.u.defn().any_kind);
            if any_kinded || self.is_nothing_arg(t) || self.u.bounds(t).is_some() || self.is_error(arg) {
                continue;
            }
            let bounds = self.declared_param_bounds(tycon, i);
            if self.type_arity(t) != expected || bounds.is_some_and(|b| !self.same_param_kinds(t, b)) {
                let shown = self.u.show_user(t);
                let bounds = bounds.map(|b| self.u.show_user(b));
                let msg = super::errors::wrong_kind_of_type_arg(&shown, bounds.as_deref());
                self.error_at(self.tpd.span(arg), msg);
                *tpe = self.u.intern_type(Type::Error);
                let node = self.tpd.get_mut(arg);
                (node.tpe, node.sym) = (Some(*tpe), None);
            }
        }
    }

    /// What about type arguments `args` of type constructor `tycon` taking `arity` is outside
    /// the subset: their number, an annotated `tycon`, an any-kinded type where a parameter of a
    /// type other than a class is not bounded by `AnyKind`, a constructor where a parameter of
    /// another kind is, a type lambda with bounded parameters unless the parameter is a class's
    /// bounded by `AnyKind`, or a class constructor where the parameter's kind is unknown.
    pub fn type_args_problem(&mut self, tycon: TypeId, arity: usize, args: &[TypeId]) -> Option<Refusal> {
        if arity != args.len() {
            return Some("wrong number of type arguments".into());
        }
        if matches!(self.u.ty(tycon), Type::Annotated(..)) {
            return Some("annotated type constructor applied".into());
        }
        let class_tycon = self.u.sym_of(tycon).is_some_and(|s| self.u.symbol(s).kind == Kind::Class);
        for (i, &a) in args.iter().enumerate() {
            let param = self.param_kind(tycon, i);
            if !class_tycon && self.u.class_symbol(a) == Some(self.u.defn().any_kind) {
                match param {
                    ParamKind::AnyKind => continue,
                    _ => return Some("AnyKind argument of a type alias or abstract type".into()),
                }
            }
            let hi = self.u.bounds(a).map(|(_, hi)| hi);
            let n = self.type_arity(hi.unwrap_or(a));
            let wildcard = hi.is_some() && n == 0;
            let class = self.u.sym_of(a).is_some_and(|s| self.u.symbol(s).kind == Kind::Class);
            let arity_known = matches!(param, ParamKind::Arity(_));
            match param {
                _ if self.is_nothing_arg(a) || *self.u.ty(a) == Type::Error => {}
                ParamKind::Arity(m) if m > 0 && wildcard => {
                    return Some("wildcard argument of a higher-kinded type parameter".into());
                }
                ParamKind::Arity(m) if m != n => return Some("type argument of another kind".into()),
                ParamKind::AnyKind if class_tycon => {}
                _ if n > 0 && (!arity_known || !class_tycon) && self.has_bounded_params(a) => {
                    return Some("type lambda argument with bounded parameters".into());
                }
                ParamKind::Unknown if n > 0 && class => {
                    return Some("class type constructor argument".into());
                }
                _ => {}
            }
        }
        None
    }

    /// Reports applied type `id` of type constructor `tycon` to `args`, of another number than
    /// `tycon` takes, as `List[Int, Int]` (`WrongNumberOfTypeArgs`), or of any if it takes none, as
    /// `Int[Int]` (`TypeDoesNotTakeParameters`). An applied abstract type takes those of its upper
    /// bound, as `F[Int]` of `F[X] <: [A] =>> Any`. `None` for a type constructor whose parameters
    /// the typer does not know: an applied class or one still completing.
    pub fn wrong_type_arg_count(&mut self, id: NodeId, tycon: TypeId, args: &[NodeId]) -> Option<TNodeId> {
        let dealiased = self.u.dealias(tycon);
        let ty = *self.u.ty(dealiased);
        let completing = |t: &Self, s| matches!(t.syms.completions.get(&s), Some(Completion::Completing(_)));
        if self.u.sym_of(tycon).is_some_and(|s| !self.u.is_class(s) && completing(self, s)) {
            return None;
        }
        let params: Vec<String> = match ty {
            Type::Sym(_, c) if self.u.full_name(c) == crate::defn::THROWS => return None,
            Type::Sym(_, c) if self.u.symbol(c).kind == Kind::Class => {
                self.u.type_params(c).iter().map(|&p| self.u.symbol(p).name.clone()).collect()
            }
            Type::Lambda { params, .. } => {
                self.u.params_of(params).iter().map(|&(n, _)| self.u.name(n).to_owned()).collect()
            }
            Type::Applied(..) if !self.u.sym_of(tycon).is_some_and(|s| !self.u.is_class(s)) => {
                let upper = self.applied_upper(dealiased)?;
                self.u
                    .lambda(upper)
                    .map(|l| l.names())
                    .unwrap_or_default()
                    .iter()
                    .map(|&n| self.u.name(n).to_owned())
                    .collect()
            }
            _ if self.type_arity(tycon) == 0 => Vec::new(),
            _ => return None,
        };
        if params.len() == args.len() {
            return None;
        }
        let shown = self.u.show_user(tycon);
        let msg = match params.is_empty() {
            true => super::errors::type_does_not_take_parameters(&shown),
            false => {
                let actual = self.written_type_args(args);
                super::errors::wrong_number_of_type_args(&shown, &params, &actual)
            }
        };
        Some(self.error(id, msg))
    }

    /// Shows type argument trees `args` for a message: a name as written, another type as `...`.
    pub fn written_type_args(&self, args: &[NodeId]) -> Vec<String> {
        let shown = |&a: &NodeId| match *self.ast.tree(a) {
            Tree::Ident { name } => self.text(name.name).to_owned(),
            _ => "...".to_owned(),
        };
        args.iter().map(shown).collect()
    }

    /// Whether type constructor `t` is a type lambda with a parameter bounded by more than `Any`.
    fn has_bounded_params(&mut self, t: TypeId) -> bool {
        let lambda = self.u.dealias(t);
        let Some(bounds) = self.u.lambda(lambda).map(|l| l.param_types()) else { return false };
        bounds.into_iter().any(|b| match self.u.bounds(b) {
            Some((_, hi)) => hi != tasty::ANY && self.u.class_symbol(hi) != Some(self.u.defn().any),
            None => false,
        })
    }

    /// Type argument `arg` as dotty's `adaptType` leaves it: a class constructor eta-expanded.
    pub fn adapted_type_arg(&mut self, arg: TNodeId) -> Result<TypeId, Refusal> {
        let tpe = self.tpd.tpe(arg);
        let Some((prefix, c)) = self.u.sym_ref(tpe) else { return Ok(tpe) };
        let projection = prefix.is_some_and(|p| self.u.applied(p).is_some());
        if projection && self.type_arity(tpe) > 0 {
            let lambda =
                self.projected_alias(tpe).ok_or(Refusal::gap("type projection constructor argument"))?;
            let node = self.tpd.get_mut(arg);
            (node.tpe, node.sym) = (Some(lambda), None);
            return Ok(lambda);
        }
        if self.u.symbol(c).kind != Kind::Class || self.u.type_params(c).is_empty() {
            return Ok(tpe);
        }
        let mut lambda = self.eta_expanded(c, tpe)?;
        if self.is_java_class_name(c) {
            lambda = self.java_eta_expanded(c, lambda)?;
        }
        let node = self.tpd.get_mut(arg);
        (node.tpe, node.sym) = (Some(lambda), None);
        Ok(lambda)
    }

    /// The `i`th type parameter tree of script class `c`'s primary constructor.
    pub fn class_param_tree(&self, c: SymbolId, i: usize) -> Option<NodeId> {
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(*self.syms.def_trees.get(&c)?) else { return None };
        let Tree::Template { constr, .. } = *self.ast.tree(rhs) else { return None };
        let Tree::DefDef { paramss, .. } = *self.ast.tree(constr) else { return None };
        let is_type_def = |&p: &NodeId| matches!(self.ast.tree(p), Tree::TypeDef { .. });
        let mut clauses = self.ast.clause_items(paramss).iter().map(|&l| self.ast.items(l));
        let clause = clauses.find(|ps| ps.first().is_some_and(is_type_def))?;
        clause.get(i).copied()
    }

    /// Whether type parameter tree `p` takes type parameters or has an upper bound that is a type
    /// lambda or names `AnyKind`.
    pub fn may_be_lambda_sub(&self, p: NodeId) -> bool {
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(p) else { return true };
        let hi = match *self.ast.tree(rhs) {
            Tree::TypeBoundsTree { hi: Some(hi), .. } => hi,
            Tree::TypeBoundsTree { hi: None, .. } => return false,
            _ => return true,
        };
        match *self.ast.tree(hi) {
            Tree::Ident { name } | Tree::Select { name, .. } => self.text(name.name) == "AnyKind",
            Tree::LambdaTypeTree { .. } => true,
            _ => false,
        }
    }
}
