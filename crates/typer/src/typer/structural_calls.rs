// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//! Calls of structural methods, applied like methods and then rewritten to `applyDynamic`
//! (dotty's `handleStructural` for method types).

use super::implicits::has_stable_erasure;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Binding, Erased, PRIMITIVE_VALUE_CLASSES, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// `qual.name` for structural method `name` of type `method`: a selection without a symbol
    /// that `structural_call` rewrites once it is applied.
    pub fn structural_method(&mut self, qual: TNodeId, name: TName, method: TypeId, span: Span) -> TNodeId {
        let select = self.tpd.node(T::Select { qualifier: qual, name }, span, Some(method), None);
        self.dynamic.structural.insert(select);
        select
    }

    /// `tree` if it is no fully applied structural method; else
    /// `qual.applyDynamic("name", classOf[P1], …)(args…)` cast to its type, the arguments of all
    /// its clauses flattened (dotty's `handleStructural`).
    pub fn structural_call(&mut self, tree: TNodeId, ctx: Ctx) -> TNodeId {
        if self.dynamic.structural.is_empty() {
            return tree;
        }
        let Some(tpe) = self.tpd.get(tree).tpe else { return tree };
        if matches!(self.u.ty(tpe), Type::Method { .. } | Type::Poly { .. }) {
            return tree;
        }
        let (mut f, mut clauses) = (tree, Vec::new());
        while let T::Apply { fun, args } = *self.tpd.tree(f) {
            clauses.push(self.tpd.items(args).to_vec());
            f = fun;
        }
        if !self.dynamic.structural.remove(&f) {
            return tree;
        }
        let T::Select { qualifier: qual, name } = *self.tpd.tree(f) else { return tree };
        let span = self.tpd.span(tree);
        let mut method = self.tpd.tpe(f);
        let mut params = Vec::new();
        while let Some((binder, ps, result)) =
            self.u.method(method).map(|m| (m.binder, m.params.to_vec(), m.result))
        {
            for &(_, p) in &ps {
                let owner = self.param_owner(p);
                let p = self.without_false_deps(p, (binder, &ps), owner);
                if self.mentions_params(p, binder, owner) || self.repeated_elem(p).is_some() {
                    return self
                        .unsupported_tree(span, "structural method of dependent or repeated parameters");
                }
                params.push(p);
            }
            method = result;
        }
        clauses.reverse();
        let args: Vec<TNodeId> = clauses.concat();
        if args.len() != params.len() {
            return self.unsupported_tree(span, "structural call with lifted or missing arguments");
        }
        let qual = match self.selectable_qual(qual, ctx) {
            Ok(q) => q,
            Err(what) => return self.unsupported_tree(span, what),
        };
        let qual_tpe = self.zonk(self.tpd.tpe(qual));
        let with_classes = self.takes_class_ofs(qual_tpe);
        if with_classes && !params.iter().all(|&p| has_stable_erasure(self, p)) {
            return self.unstable_erasure_error(name, span);
        }
        let class_ofs = match with_classes {
            true => match self.class_ofs(f, params.len()) {
                Some(class_ofs) => class_ofs,
                None => {
                    return self
                        .unsupported_tree(span, "structural parameter of an array, value class or no class");
                }
            },
            false => Vec::new(),
        };
        let text = self.text(name.name).to_owned();
        let (fun, literal) = self.structural_fun(qual, nme::APPLY_DYNAMIC, &text, self.tpd.span(f));
        let first: Vec<NodeId> = std::iter::once(literal).chain(class_ofs).collect();
        let (inner, _) = self.applied(fun, &first);
        let spliced: Vec<NodeId> = args.into_iter().map(|a| self.spliced(a)).collect();
        let (outer, _) = self.applied(inner, &spliced);
        let call = self.typed(outer, Pt::Any, ctx);
        if with_classes {
            self.written_class_ofs(call);
        }
        self.structural_cast(span, (qual, call), tpe, ctx)
    }

    /// Reports structural method `name` called at `span` with a parameter of no stable erasure, as
    /// `def put(x: T): Int` of a type parameter `T`, and returns an error tree.
    fn unstable_erasure_error(&mut self, name: TName, span: Span) -> TNodeId {
        let text = self.text(name.name);
        let reason = "has a parameter type with an unstable erasure";
        self.error_at(span, format!("Structural access not allowed on method {text} because it {reason}"));
        self.error_tree(span)
    }

    /// The method owning a parameter `t` refers to, if any.
    fn param_owner(&mut self, t: TypeId) -> Option<tasty::SymbolId> {
        let mut owner = None;
        self.u.map_type(t, &mut |u, part| {
            if let Some(s) = u.sym_of(part)
                && u.symbol(s).kind == tasty::Kind::Param
            {
                owner = owner.or(u.symbol(s).owner);
            }
            None
        });
        owner
    }

    /// Refuses the structural methods no application rewrote.
    pub fn check_structural_calls(&mut self) {
        let spans: Vec<Span> = self.dynamic.structural.iter().map(|&s| self.tpd.span(s)).collect();
        if let Some(&span) = spans.iter().min_by_key(|s| (s.start(), s.end())) {
            self.unsupported_at(span, "structural method applied through another tree");
        }
    }

    /// Whether the `applyDynamic` of `qual_tpe` takes the parameter classes after the name,
    /// `(name: String, paramClasses: Class[?]*)` (dotty's `addClassOfs`).
    fn takes_class_ofs(&mut self, qual_tpe: TypeId) -> bool {
        let class = self.resolve_full_name("java.lang.Class", true);
        let members = self.type_members(qual_tpe, nme::APPLY_DYNAMIC);
        members.into_iter().any(|m| {
            let info = self.u.member_info(qual_tpe, m);
            let Some(Binding { params: &[_, (_, p)], .. }) = self.u.method(info) else { return false };
            self.repeated_elem(p).is_some_and(|e| self.u.class_symbol(e) == class)
        })
    }

    /// The untyped `classOf[C]` of the erased classes of the `arity` parameters of structural method
    /// `f`, opaque types as their right-hand sides (dotty's `classOfs`); `None` for an array or value class.
    fn class_ofs(&mut self, f: TNodeId, arity: usize) -> Option<Vec<NodeId>> {
        let class_class = self.resolve_full_name("java.lang.Class", true)?;
        let (erased, _) = self.u.erased_method_type(self.tpd.tpe(f));
        let classes: Option<Vec<SymbolId>> = erased.iter().map(|e| self.erased_param_class(e)).collect();
        let classes = classes.filter(|c| c.len() == arity)?;

        let at = self.tpd.span(f).end_pos();
        let mut elems = Vec::new();
        for class in classes {
            let erased = crate::defn::type_ref(self.u, class);
            let tpe = crate::defn::applied(self.u, class_class, vec![erased]);
            let literal = self.tpd.node(T::ClassLiteral { tpe: erased }, at, Some(tpe), None);
            elems.push(self.spliced(literal));
        }
        Some(elems)
    }

    /// The class of erased parameter type `e`; `None` for an array or a value class.
    fn erased_param_class(&mut self, e: &Erased) -> Option<SymbolId> {
        let class = match e {
            Erased::Prim(p) => self.resolve_full_name(PRIMITIVE_VALUE_CLASSES["zcbsijfd".find(*p)?], true)?,
            Erased::Class(name) => self.u.class_of_binary_name(name)?,
            Erased::Nothing => self.u.defn().nothing,
            Erased::Null => self.u.defn().null,
            Erased::Unit | Erased::Array(_) | Erased::Value(..) => return None,
        };
        (self.u.underlying(class).is_none()).then_some(class)
    }

    /// Marks the element type of the `classOf` sequence of `applyDynamic` call `call` written,
    /// as dotty's `addClassOfs` gives it.
    fn written_class_ofs(&mut self, call: TNodeId) {
        let mut f = call;
        while let T::Apply { fun, args } = *self.tpd.tree(f) {
            if let [_, seq] = *self.tpd.items(args)
                && let T::Typed { expr, .. } = *self.tpd.tree(seq)
                && let T::SeqLiteral { elemtpt, .. } = *self.tpd.tree(expr)
                && !matches!(self.tpd.tree(fun), T::Apply { .. })
            {
                self.tpd.get_mut(elemtpt).tree = T::TypeTree { inferred: false };
            }
            f = fun;
        }
    }

    /// The untyped `qual.selector` at `span` and the literal `"name"` after it (dotty's
    /// `structuralCall`).
    pub fn structural_fun(
        &mut self,
        qual: TNodeId,
        selector: &str,
        name: &str,
        span: Span,
    ) -> (NodeId, NodeId) {
        let qualifier = self.spliced(qual);
        let selector = TName { name: self.name(selector), is_type: false };
        let fun = self.ast.node(Tree::Select { qualifier, name: selector });
        self.ast.with_span(fun, span);
        (fun, self.string_literal(&tasty::encode(name), span.end_pos()))
    }
}
