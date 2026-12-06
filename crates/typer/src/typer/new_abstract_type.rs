// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! `new T` of a type parameter, an abstract type member or a type lambda `T`, and the `new`s
//! `typed_new` checks otherwise than as instantiations.

use super::Typer;
use super::not_found::path_to;
use crate::ctx::{Ctx, Mode};
use crate::tpd::TNodeId;
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, Type, TypeId};

/// The `new`s of parents, applied constructor types and annotations, which `typed_new` checks
/// otherwise than as instantiations.
#[derive(Default)]
pub struct News {
    /// The `new`s not checked as instantiations: those of parent calls and of applied constructor
    /// types (dotty's `noCheckNews`).
    pub unchecked: FxHashSet<NodeId>,
    /// The `new`s of annotations, which may create a Java annotation, each with its annotation.
    pub of_annotations: FxHashMap<NodeId, NodeId>,
    /// The `new`s within Java annotations, which are not checked (dotty's
    /// `PostTyper.inJavaAnnot`).
    pub in_java_annotations: FxHashSet<NodeId>,
}

impl Typer<'_> {
    /// Whether `tpe`, dealiased, is or applies a type parameter or an abstract type member.
    pub fn is_abstract_new_type(&mut self, tpe: TypeId) -> bool {
        let dealiased = self.u.dealias(tpe);
        let tycon = self.u.applied(dealiased).map_or(dealiased, |(tycon, _)| tycon);
        self.u.sym_of(tycon).is_some_and(|s| matches!(self.u.symbol(s).kind, Kind::TypeParam | Kind::Type))
    }

    /// Reports dotty's `NotClassType` for `new` `id` of `tpe` in `ctx`, a type parameter or
    /// abstract type member whose upper bound is a class with a constructor: `new T` of `type T
    /// <: B`; at the start of the constructor call.
    pub fn check_new_of_abstract_type(&mut self, id: NodeId, tpe: TypeId, ctx: Ctx) {
        let Some(c) = self.u.class_symbol(tpe) else { return };
        if self.class_members(c, nme::CONSTRUCTOR).is_empty() {
            return;
        }
        let shown = self.u.show_user(tpe);
        let span = self.constructor_call(id, ctx).map_or(self.ast.span(id), |call| self.ast.span(call));
        self.post_typer_error(span.start_pos(), super::errors::not_class_type(&shown));
    }

    /// The outermost application of the constructor selected from `new` `id` in `ctx`: `new
    /// T(1)(2)` for `new T`.
    fn constructor_call(&mut self, id: NodeId, ctx: Ctx) -> Option<NodeId> {
        let root = self.enclosing_definition(id, ctx)?;
        let mut path = Vec::new();
        if !path_to(self.ast, root, id, &mut path) {
            return None;
        }
        let mut call = None;
        for w in path.windows(2).rev() {
            match *self.ast.tree(w[0]) {
                Tree::Select { qualifier, .. } if qualifier == w[1] => {}
                Tree::TypeApply { fun, .. } | Tree::Apply { fun, .. } if fun == w[1] => call = Some(w[0]),
                _ => break,
            }
        }
        call
    }

    /// Dotty's error for selection `id` of the constructor of `qual_tpe`, which has none, in
    /// `ctx`: `new T` of a type parameter `T` or of an abstract type member of `this`; `None`
    /// for other types, a type parameter with bounds, or where the path to it is not certain.
    pub fn no_constructor(&mut self, id: NodeId, qual_tpe: TypeId, ctx: Ctx) -> Option<TNodeId> {
        if ctx.mode.is(Mode::PATTERN)
            || self.u.symbol(ctx.owner).name == nme::CONSTRUCTOR
            || !self.certain_path(id, ctx, false)
        {
            return None;
        }
        let t = self.zonk(qual_tpe);
        let prefix = match *self.u.ty(t) {
            Type::Sym(prefix, _) => prefix,
            Type::TypeRef(prefix, _) => Some(prefix),
            _ => return None,
        };
        let sym = self.u.sym_of(t)?;
        let abstract_member = self.u.symbol(sym).kind == Kind::Type
            && self.u.alias_of(sym).is_none()
            && prefix.is_some_and(|p| matches!(*self.u.ty(p), Type::This(_)));
        if self.u.symbol(sym).kind != Kind::TypeParam && !abstract_member || self.mentions_bounded_param(&[t])
        {
            return None;
        }
        let shown = self.u.show_user(t);
        Some(self.error(id, format!("{shown} does not have a constructor")))
    }

    /// Reports dotty's error for `new` `id` of `tpe` written as `tpt` if it is a type lambda or a
    /// singleton type, as `new hello.type()` (E170), none for other types.
    pub fn new_of_non_class(&mut self, id: NodeId, tpt: NodeId, tpe: TypeId) -> Option<TNodeId> {
        if self.u.lambda(tpe).is_some() {
            return Some(self.new_of_type_lambda(id, tpt, tpe));
        }
        if !self.u.is_singleton(tpe) {
            return None;
        }
        let shown = self.u.show_user(tpe);
        Some(self.error(id, super::errors::not_class_type(&shown)))
    }

    /// Reports dotty's error for `new` `id` of type lambda `tpe` written as `tpt`: `new ([A] =>>
    /// Int)`, `@([A] =>> Int)`; at the start of the annotation or of `tpt`.
    pub fn new_of_type_lambda(&mut self, id: NodeId, tpt: NodeId, tpe: TypeId) -> TNodeId {
        let mut span = self.ast.parens_span(tpt).unwrap_or_else(|| self.ast.span(tpt));
        if let Some(&annot) = self.news.of_annotations.get(&id) {
            span = span.with_start(self.ast.span(annot).start());
        }
        let span = span.with_point(span.start());
        let shown = self.u.show_user(tpe);
        self.error_at(span, format!("{shown} does not have a constructor"));
        self.error_tree(span)
    }
}
