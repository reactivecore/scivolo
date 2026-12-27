//! Whether dotty takes the types of two methods' parameters that show the same for one type
//! (`==`): it does not for one written in a source file and one read from TASTy or a class file.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId};

/// Where the types of a method's parameters come from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Source,
    Tasty,
    Java,
}

/// How the type of a parameter relates to one of another method that shows the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Same,
    Different,
    /// The type of a parameter that mentions type parameters comes from their arguments.
    Unknown,
}

impl Typer<'_> {
    /// Collects the spans of the arguments of the calls in `t`, an outer call's first, with the
    /// relation of the types of their parameters to those of `method`: different for one with a
    /// type variable, as `T` in `List(x)`, which is a type of its own also once solved.
    pub fn nested_args(&mut self, t: TNodeId, method: SymbolId) -> Vec<(Span, Relation)> {
        let origin = self.param_origin(method);
        let mut relations = Vec::new();
        for call in self.tpd.subtrees(t) {
            let T::Apply { fun, args } = *self.tpd.tree(call) else { continue };
            let Some(tpe) = self.tpd.get(fun).tpe else { continue };
            let info = self.method_info(tpe).unwrap_or(tpe);
            let Type::Method { params, .. } = *self.u.ty(info) else { continue };
            let nested = self.tpd.sym(self.tpd.meth_part(fun)).and_then(|m| self.param_origin(m));
            let relation = match (origin, nested) {
                (Some(a), Some(b)) if a == b => Relation::Same,
                (Some(_), Some(_)) => Relation::Different,
                _ => Relation::Unknown,
            };

            let params = self.u.params_of(params).to_vec();
            for (i, &arg) in self.tpd.items(args).iter().enumerate() {
                let param = params.get(i).or(params.last());
                let open = param.is_some_and(|&(_, p)| self.has_raw_vars(p));
                let mut spans = Vec::new();
                self.result_spans(arg, &mut spans);
                let relation = if open { Relation::Different } else { relation };
                relations.extend(spans.into_iter().map(|s| (s, relation)));
            }
        }
        relations
    }

    /// Determines where the types of the parameters of method `m` come from; `None` where one
    /// mentions a type parameter.
    fn param_origin(&mut self, m: SymbolId) -> Option<Origin> {
        self.complete(m);
        let info = self.u.info(m);
        let mut clause = self.u.strip_poly(info);
        while let Type::Method { params, result, .. } = *self.u.ty(clause) {
            let params = self.u.params_of(params).to_vec();
            if params.iter().any(|&(_, p)| self.mentions_type_param(p)) {
                return None;
            }
            clause = result;
        }
        Some(match self.is_of_run(m) {
            true => Origin::Source,
            false if self.is_java_member(m) => Origin::Java,
            false => Origin::Tasty,
        })
    }

    /// Whether `t` refers to a type parameter of a class or method.
    fn mentions_type_param(&self, t: TypeId) -> bool {
        self.u.any_part(t, &mut |u, part| {
            u.param_ref(part).is_some() || u.sym_of(part).is_some_and(|s| u.symbol(s).kind == Kind::TypeParam)
        })
    }

    /// Whether `t` has type variables, solved ones included.
    pub fn has_raw_vars(&self, t: TypeId) -> bool {
        self.u.any_part(t, &mut |u, part| matches!(u.ty(part), Type::Var(_)))
    }
}
