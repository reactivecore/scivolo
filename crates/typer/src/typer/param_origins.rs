//! Whether dotty takes the types of two methods' parameters that show the same for one type
//! (`==`): it compares prefixes and designators, a symbol or a name, without following aliases.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Span, Tree};
use tasty::{Kind, NameId, SymbolId, Type, TypeId, Universe};

/// A parameter of the method of a call.
#[derive(Clone, Copy)]
pub struct CallParam {
    pub method: SymbolId,
    pub name: NameId,
    /// Its type in the call, for a repeated one that of its elements.
    pub formal: TypeId,
}

/// Where the type of a method's parameter comes from.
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
    /// The type may be written in another way (`Q` or `p.Q`), or a type parameter in it stands for
    /// a type of unknown origin.
    Unknown,
}

impl Typer<'_> {
    /// Collects the spans of the arguments of the calls in `t`, an outer call's first, with the
    /// relation of the types of their parameters to that of `param`: different for one with a
    /// type variable, as `T` in `List(x)`, which is a type of its own also once solved.
    pub fn nested_args(&mut self, t: TNodeId, param: CallParam) -> Vec<(Span, Relation)> {
        let mut relations = Vec::new();
        for call in self.tpd.subtrees(t) {
            let T::Apply { fun, args } = *self.tpd.tree(call) else { continue };
            let Some(tpe) = self.tpd.get(fun).tpe else { continue };
            let info = self.method_info(tpe).unwrap_or(tpe);
            let Type::Method { params, .. } = *self.u.ty(info) else { continue };
            let method = self.tpd.sym(self.tpd.meth_part(fun));

            let params = self.u.params_of(params).to_vec();
            for (i, &arg) in self.tpd.items(args).to_vec().iter().enumerate() {
                let Some(&(name, declared)) = params.get(i).or(params.last()) else { continue };
                let formal = self.param_value_type(declared);
                let relation = match method {
                    _ if self.has_raw_vars(formal) => Relation::Different,
                    Some(method) => self.param_relation(param, CallParam { method, name, formal }),
                    None => Relation::Unknown,
                };
                let mut spans = Vec::new();
                self.result_spans(arg, &mut spans);
                relations.extend(spans.into_iter().map(|s| (s, relation)));
            }
        }
        relations
    }

    /// Determines how the types of parameters `a` and `b` relate if they show the same. The same
    /// parameter has one type, also another of the same owner written alike, and one primitive
    /// type has one spelling in all sources, or in all TASTy or class files. A source file refers
    /// to a class by its symbol, TASTy by its name, and a class file without the path to it.
    fn param_relation(&mut self, a: CallParam, b: CallParam) -> Relation {
        let (declared_a, declared_b) = (self.declared_type(a), self.declared_type(b));
        let (Some(type_a), Some(type_b)) = (declared_a, declared_b) else { return Relation::Unknown };
        let (origin_a, origin_b) = (self.origin(a.method), self.origin(b.method));
        if origin_a != origin_b {
            let named = self
                .u
                .any_part(type_a, &mut |u, part| matches!(u.ty(part), Type::Sym(..) | Type::TypeRef(..)));
            return if named { Relation::Different } else { Relation::Unknown };
        }
        let same_param = (a.method, a.name) == (b.method, b.name);
        let primitive = self.primitive_class(type_a);
        let same_primitive = primitive.is_some() && primitive == self.primitive_class(type_b);
        let alike = same_param || same_primitive || type_a == type_b && self.written_alike(a, b);
        if alike && self.zonk(a.formal) == self.zonk(b.formal) { Relation::Same } else { Relation::Unknown }
    }

    /// Finds the primitive value class that `t` refers to, not by an alias.
    fn primitive_class(&mut self, t: TypeId) -> Option<SymbolId> {
        referred(self.u, t).filter(|&s| self.u.is_primitive_value_class(s))
    }

    /// Finds the type `param` is declared with; `None` where it mentions a type parameter.
    fn declared_type(&mut self, param: CallParam) -> Option<TypeId> {
        self.complete(param.method);
        let info = self.u.info(param.method);
        let mut clause = self.u.strip_poly(info);
        while let Type::Method { params, result, .. } = *self.u.ty(clause) {
            let found = self.u.params_of(params).iter().find(|&&(n, _)| n == param.name).copied();
            if let Some((_, declared)) = found {
                let declared = self.param_value_type(declared);
                return (!self.mentions_type_param(declared)).then_some(declared);
            }
            clause = result;
        }
        None
    }

    /// Returns the type of the values passed to a parameter of type `t`: `T` for `=> T` and `T*`.
    fn param_value_type(&mut self, t: TypeId) -> TypeId {
        let value = self.u.by_name(t).unwrap_or(t);
        self.repeated_param_elem(value).unwrap_or(value)
    }

    fn origin(&mut self, method: SymbolId) -> Origin {
        match self.is_of_run(method) {
            true => Origin::Source,
            false if self.is_java_member(method) => Origin::Java,
            false => Origin::Tasty,
        }
    }

    /// Tells whether the types of parameters `a` and `b` of methods of one owner in a source file
    /// are written with the same names.
    fn written_alike(&self, a: CallParam, b: CallParam) -> bool {
        self.u.symbol(a.method).owner == self.u.symbol(b.method).owner
            && match (self.written_type(a), self.written_type(b)) {
                (Some(x), Some(y)) => self.same_names(x, y),
                _ => false,
            }
    }

    /// Finds the type tree of `param` in the definition of its method.
    fn written_type(&self, param: CallParam) -> Option<NodeId> {
        let def = *self.syms.def_trees.get(&param.method)?;
        let Tree::DefDef { paramss, .. } = *self.ast.tree(def) else { return None };
        let params = self.ast.clause_items(paramss).iter().flat_map(|&c| self.ast.items(c));
        params.into_iter().find_map(|&p| match *self.ast.tree(p) {
            Tree::ValDef { name, tpt, .. } if self.names.text(name.name) == self.u.name(param.name) => {
                Some(tpt)
            }
            _ => None,
        })
    }

    /// Tells whether type trees `a` and `b` have the same form and names.
    fn same_names(&self, a: NodeId, b: NodeId) -> bool {
        let (x, y) = (self.ast.tree(a), self.ast.tree(b));
        let same_name = match (x, y) {
            (Tree::Ident { name: n }, Tree::Ident { name: m }) => n == m,
            (Tree::Select { name: n, .. }, Tree::Select { name: m, .. }) => n == m,
            _ => std::mem::discriminant(x) == std::mem::discriminant(y),
        };
        let (xs, ys) = (self.ast.child_nodes(a), self.ast.child_nodes(b));
        same_name && xs.len() == ys.len() && xs.iter().zip(&ys).all(|(&x, &y)| self.same_names(x, y))
    }

    /// Whether `t` refers to a type parameter of a class or method.
    fn mentions_type_param(&mut self, t: TypeId) -> bool {
        self.mentions_type_symbol(t) || self.u.any_part(t, &mut |u, part| u.param_ref(part).is_some())
    }

    /// Whether `t` refers to the symbol of a type parameter of a class or method, as code in its
    /// scope does.
    pub fn mentions_type_symbol(&mut self, t: TypeId) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            referred(u, part).is_some_and(|s| u.symbol(s).kind == Kind::TypeParam)
        })
    }

    /// Whether `t` has type variables, solved ones included.
    pub fn has_raw_vars(&self, t: TypeId) -> bool {
        self.u.any_part(t, &mut |u, part| matches!(u.ty(part), Type::Var(_)))
    }
}

/// Finds the symbol that type `t` refers to, without following an alias.
fn referred(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    u.sym_of(t).or_else(|| u.resolve_ref(t))
}
