// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala

use super::excluded::{excluded_def_or_use, excluded_qualifier};
use super::{Extractor, has_length};
use crate::semanticdb::occurrences::REFERENCE;
use crate::tpd::{List, TNodeId, Tree};
use crate::typer::bean_properties::is_bean_accessor;
use names::name_kinds::SETTER_SUFFIX;
use names::nme;
use syntax::ast::{Span, TName};
use tasty::defn::RUNTIME_EXPR;
use tasty::tags::{INLINE, TRANSPARENT};
use tasty::{SymbolId, Type, Universe};

/// The package of `ANNOTATION`.
const ANNOTATION_PACKAGE: &str = "scala.annotation";

/// The class every annotation class extends.
const ANNOTATION: &str = "Annotation";

impl Extractor<'_> {
    /// Records the reference of identifier `t`, named `name`, unless it is a term wildcard; a type
    /// wildcard of a pattern stands for `Any`.
    pub fn ident(&mut self, t: TNodeId, name: TName) {
        let wildcard = !name.is_type && self.names.text(name.name) == nme::WILDCARD;
        let Some(sym) = self.tpd.sym(t).filter(|_| !wildcard) else {
            return;
        };
        if let Some(sym) = self.class_type_param(sym) {
            self.use_guarded(None, sym, self.tpd.span(t));
        }
    }

    /// Finds the references in selection `t` from `qualifier`, then records the selected member at
    /// its name.
    pub fn select(&mut self, t: TNodeId, qualifier: TNodeId) {
        if self.is_staging_call(qualifier) {
            return;
        }
        if has_length(self.tpd.span(qualifier)) {
            self.traverse(qualifier);
        }
        let Some(sym) = self.tpd.sym(t).and_then(|s| self.class_type_param(s)) else { return };
        self.use_guarded(self.tpd.sym(qualifier), sym, self.select_span(t));
    }

    /// Finds the references in call `t`, `fun(args)`, and its synthetic: of a named argument its
    /// value's, or the right-hand side's of the definition it was lifted into, then its name as
    /// the parameter's.
    pub fn apply(&mut self, t: TNodeId, fun: TNodeId, args: List) {
        self.traverse(fun);
        self.synthetic(t);
        let Some(method) = self.tree_symbol(fun) else { return };
        for &a in self.tpd.items(args) {
            let Tree::NamedArg { name, arg } = *self.tpd.tree(a) else {
                self.traverse(a);
                continue;
            };
            let lifted = self.tpd.sym(arg).and_then(|s| self.local_bodies.get(&s).copied());
            self.traverse(lifted.unwrap_or(arg));
            let name = self.names.text(name.name);
            let symbol = self.symbols.param_name(self.u, method, name);
            let start = self.tpd.span(a).start();
            self.occurrence(Span::new(start, start + name.len() as u32, start), symbol, REFERENCE);
        }
    }

    /// Records assignment `lhs = rhs` as a reference of the setter of `lhs`, or of `lhs` if it has
    /// none, then finds the references in `lhs`'s qualifier and in `rhs`.
    pub fn assign(&mut self, lhs: TNodeId, rhs: TNodeId) {
        let qualifier = match *self.tpd.tree(lhs) {
            Tree::Select { qualifier, .. } => self.tpd.sym(qualifier),
            _ => None,
        };
        if let Some(sym) = self.tpd.sym(lhs).filter(|&s| !excluded_use(self.u, qualifier, s)) {
            let setter = self.setter(sym).unwrap_or(sym);
            let at = match self.tpd.tree(lhs) {
                Tree::Select { .. } => self.select_span(lhs),
                _ => self.tpd.span(lhs),
            };
            self.use_at(setter, at);
            self.traverse_children(lhs);
        }
        self.traverse(rhs);
    }

    /// Records the type that type tree `t` stands for if its name is written there.
    pub fn type_tree(&mut self, t: TNodeId) {
        let span = self.tpd.span(t);
        let Type::Sym(_, sym) = *self.u.ty(self.tpd.tpe(t)) else { return };
        if self.u.symbol(sym).kind.is_type() && self.name_present(sym, span, None) {
            self.use_guarded(None, sym, span);
        }
    }

    /// Finds the references and synthetics in the body of definition `t` of `sym` if it is a
    /// `transparent inline` method and the body no type ascription, then in its annotations (dotty's `traverseAnnotsOfDefinition`, whose first
    /// annotation is such a method's body); none in a bean accessor, which dotty adds later.
    pub fn definition_annotations_of(&mut self, t: TNodeId, sym: SymbolId) {
        if is_bean_accessor(self.u, sym) {
            return;
        }
        let flags = self.u.symbol(sym).flags;
        if let Tree::DefDef { rhs: Some(rhs), .. } = *self.tpd.tree(t)
            && flags.has(INLINE)
            && flags.has(TRANSPARENT)
            && has_length(self.tpd.span(rhs))
            && !matches!(self.tpd.tree(rhs), Tree::Typed { .. })
        {
            self.traverse(rhs);
        }
        self.definition_annotations(sym);
    }

    /// Finds the references in the annotations of definition `sym` written in the source
    /// (dotty's `traverseAnnotsOfDefinition`).
    pub fn definition_annotations(&mut self, sym: SymbolId) {
        let tpd = self.tpd;
        for &annot in tpd.annotations(sym) {
            if has_length(tpd.span(annot)) && !matches!(tpd.tree(annot), Tree::Typed { .. }) {
                self.traverse(annot);
            }
        }
    }

    /// Records a reference of `sym`, selected from `qualifier` if any, at `span` unless the span
    /// is empty or the reference is excluded (dotty's `registerUseGuarded`).
    pub fn use_guarded(&mut self, qualifier: Option<SymbolId>, sym: SymbolId, span: Span) {
        if !excluded_use(self.u, qualifier, sym) && !(span.exists() && span.start() == span.end()) {
            self.use_at(sym, span);
        }
    }

    fn use_at(&mut self, sym: SymbolId, span: Span) {
        let symbol = self.symbols.name(self.u, sym, None);
        self.occurrence(span, symbol, REFERENCE);
    }

    /// Determines the span of the name of selection `t`: from its point, of a right-associative
    /// operator from its start, else after the qualifier (dotty's `selectSpan`, `nameSpan`).
    pub fn select_span(&self, t: TNodeId) -> Span {
        let Tree::Select { qualifier, name } = *self.tpd.tree(t) else { return self.tpd.span(t) };
        let (span, qualifier) = (self.tpd.span(t), self.tpd.span(qualifier));
        if qualifier.end() >= span.end() {
            return Span::new(qualifier.end(), span.end(), qualifier.end());
        }
        let point = span.point();
        match qualifier.exists() && qualifier.start() > point {
            true => Span::new(span.start(), span.start() + self.names.text(name.name).len() as u32, point),
            false => Span::new(point, span.end(), point),
        }
    }

    /// Determines whether `qualifier` is the synthetic `scala.quoted.runtime.Expr` of a quote
    /// `'{ e }` or a splice `${ e }`, which dotty keeps as `Quote` and `Splice` trees.
    fn is_staging_call(&mut self, qualifier: TNodeId) -> bool {
        let Some(sym) = self.tpd.sym(qualifier).filter(|_| self.tpd.span(qualifier).is_synthetic()) else {
            return false;
        };
        self.u.module_class(sym).is_some_and(|c| self.u.has_full_name(c, RUNTIME_EXPR))
    }

    /// Maps a type parameter of a constructor to the class's of the same name (dotty's
    /// `adjustIfCtorTyparam`).
    fn class_type_param(&mut self, sym: SymbolId) -> Option<SymbolId> {
        let s = self.u.symbol(sym);
        let Some(ctor) = s.owner.filter(|&o| s.kind.is_type() && self.u.is_constructor(o)) else {
            return Some(sym);
        };
        let (name, class) = (s.name.clone(), self.u.symbol(ctor).owner?);
        self.u.member(class, &name).into_iter().find(|&m| self.u.symbol(m).kind.is_type())
    }

    /// The setter of `sym` declared beside it (dotty's `matchingSetter`).
    fn setter(&mut self, sym: SymbolId) -> Option<SymbolId> {
        let owner = self.u.symbol(sym).owner?;
        let name = format!("{}{SETTER_SUFFIX}", self.u.symbol(sym).name);
        self.u.decls_named(owner, &name).into_iter().next()
    }
}

/// Determines whether a reference of `sym` selected from `qualifier` gets no occurrence: one
/// `excluded_def_or_use` excludes, an annotation's constructor, `$asInstanceOf$`, a member of
/// `<special-ops>`, or a selection from a qualifier `excluded_qualifier` excludes (dotty's
/// `excludeUse`).
fn excluded_use(u: &mut Universe, qualifier: Option<SymbolId>, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let owner = s.owner;
    let cast = s.name == nme::AS_INSTANCE_OF_PM && owner == Some(u.defn().any);
    excluded_def_or_use(u, sym)
        || cast
        || owner.is_some_and(|o| u.package(nme::OPS_PACKAGE) == Some(o))
        || qualifier.is_some_and(|q| excluded_qualifier(u, q))
        || u.is_constructor(sym) && owner.is_some_and(|o| is_annotation_class(u, o))
}

/// Determines whether class `c` extends `scala.annotation.Annotation`.
fn is_annotation_class(u: &mut Universe, c: SymbolId) -> bool {
    let Some(package) = u.package(ANNOTATION_PACKAGE) else { return false };
    let annotation = u.decls_named(package, ANNOTATION).into_iter().find(|&a| u.is_class(a));
    annotation.is_some_and(|a| u.derives_from(c, a))
}
