// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Parameter types of function values from a callee typed ahead, as the generic `f` of `f(_)`
//! (dotty's `calleeType` in `typedFunctionValue`).

use super::protos::FunProto;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{Attrs, NodeId, TName, Tree};
use tasty::{Kind, Type, TypeId};

/// The name of the arguments a callee is typed against, which no definition has.
const UNKNOWN_ARG: &str = "<unknown argument>";

/// The types a callee gives the parameters of a function value, and the function's body.
pub struct CalleeParams {
    pub types: Vec<CalleeParam>,
    /// The body, the callee in it spliced if it was typed ahead.
    pub body: NodeId,
}

/// The type a callee gives a parameter, `Seq[A]` for a repeated one of type `A*`.
#[derive(Clone, Copy)]
pub struct CalleeParam {
    pub tpe: TypeId,
    pub repeated: bool,
}

impl Typer<'_> {
    /// Types the function of application `app` in `ctx` against unknown arguments, as `one` of
    /// `one(_)` with `def one[A](a: A)(using T)`: a generic one applied to fresh type variables,
    /// leading `using` clauses to their arguments. Gives the types, with those variables, of its
    /// parameters at `positions`, and `app` with the typed function spliced; `None`, and nothing
    /// typed, if that fails, as for an overloaded function that the number of arguments does not
    /// decide, or if a type refers to another parameter (dotty's `calleeType`).
    pub fn typed_callee_params(
        &mut self,
        app: NodeId,
        positions: &[usize],
        ctx: Ctx,
    ) -> Option<CalleeParams> {
        let Tree::Apply { args, .. } = *self.ast.tree(app) else { return None };
        let (types, callee) = self.tried(|t| {
            let callee = t.callee_of_unknown(app, ctx)?;
            let info = t.method_info(t.tpd.tpe(callee)).unwrap_or(t.tpd.tpe(callee));
            let info = t.zonk(info);
            Some((t.param_types_at(info, positions)?, callee))
        })?;

        let spliced = self.spliced(callee);
        self.splice_owners.insert(spliced, ctx.owner);
        let body = self.ast.copy_node(app);
        self.ast.get_mut(body).tree = Tree::Apply { fun: spliced, args };
        Some(CalleeParams { types, body })
    }

    /// Types the function of application `app` against as many unknown arguments as `app` has.
    fn callee_of_unknown(&mut self, app: NodeId, ctx: Ctx) -> Option<TNodeId> {
        let Tree::Apply { fun, args } = *self.ast.tree(app) else { return None };
        let name = TName { name: self.name(UNKNOWN_ARG), is_type: false };
        let spans: Vec<_> = self.ast.items(args).iter().map(|&a| self.ast.span(a)).collect();
        let mut unknown = Vec::new();
        for span in spans {
            let arg = self.ast.node(Tree::Ident { name });
            self.ast.with_span(arg, span);
            unknown.push(arg);
        }
        let using = self.ast.attrs(app).contains(Attrs::USING_APPLY);
        let pt = Pt::Fun(self.protos.len());
        self.protos.push(FunProto {
            args: unknown,
            ctx,
            typed: None,
            pt: Pt::Any,
            member: None,
            deep: false,
            dual: None,
            using,
        });

        let f = self.typed(fun, pt, ctx);
        let f = self.with_apply(f, pt, ctx).ok()?;
        if self.is_pending_dynamic(f) || self.is_error(f) {
            return None;
        }
        let f = self.with_all_type_vars(f).ok()?;
        let g = self.with_using_args(f, using, pt, ctx).ok()?;
        if g == f {
            return Some(f);
        }
        let applied = self.with_apply(g, pt, ctx).ok()?;
        self.with_all_type_vars(applied).ok()
    }

    /// The types of the parameters at `positions` of a method of type `info`, a repeated one as
    /// `Seq`; `None` if one refers to a parameter or `info` is no such method type.
    pub fn param_types_at(&mut self, info: TypeId, positions: &[usize]) -> Option<Vec<CalleeParam>> {
        let formals = self.u.method(info)?.param_types();
        let mut types = Vec::new();
        for &i in positions {
            let &p = formals.get(i)?;
            let elem = self.repeated_elem(p);
            let p = match elem {
                Some(elem) => self.seq_of(elem)?,
                None => p,
            };
            let value = self.u.by_name(p).unwrap_or(p);
            let local = self.u.any_part(value, &mut |u, part| {
                matches!(*u.ty(part), Type::Param(..) | Type::ByName(_))
                    || u.sym_of(part).is_some_and(|s| u.symbol(s).kind == Kind::Param)
            });
            if local {
                return None;
            }
            types.push(CalleeParam { tpe: p, repeated: elem.is_some() });
        }
        Some(types)
    }
}
