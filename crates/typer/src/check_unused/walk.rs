// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The walk over a typed source file: the scopes around each tree, and the references it resolves
//! (dotty's `CheckUnused.transformIdent`, `transformSelect`, `transformTypeTree`, `transformInlined`).

use super::prefixes::{class_of, is_effective_root, prefix_of, type_symbol};
use super::{CheckUnused, Scope};
use crate::Typer;
use crate::tpd::{List, Mark, TNodeId, Tree as T};
use names::nme;
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::tags::INLINE;
use tasty::{SymbolId, Type, TypeId};

/// How many prefixes of a synthetic reference are resolved (dotty's `loopOverPrefixes`).
const MAX_PREFIXES: usize = 10;

/// The package of `summonFrom` and `deferred`.
const COMPILETIME: &str = "scala.compiletime";

/// The method whose call is a match without selector.
const SUMMON_FROM: &str = "summonFrom";

/// A step of the walk.
enum Step {
    Enter(TNodeId),
    /// Opens the scope of an import, after its path.
    Import(TNodeId),
    /// Leaves a tree: drops the scopes and inline calls entered since, and the inline method.
    Leave {
        scopes: usize,
        inlineds: usize,
        inliner: bool,
    },
}

/// Collects the definitions of typed source file `root`.
pub fn definitions(typer: &Typer, root: TNodeId) -> FxHashSet<SymbolId> {
    let defs =
        typer.tpd.subtrees(root).into_iter().filter(|&t| {
            matches!(typer.tpd.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. })
        });
    defs.filter_map(|t| typer.tpd.sym(t)).collect()
}

impl CheckUnused {
    /// Resolves the references in typed tree `root` and records its imports.
    pub fn walk(&mut self, typer: &mut Typer, root: TNodeId) {
        let mut todo = vec![Step::Enter(root)];
        while let Some(step) = todo.pop() {
            match step {
                Step::Enter(t) => self.enter(typer, t, &mut todo),
                Step::Import(t) => self.open_import(typer, t),
                Step::Leave { scopes, inlineds, inliner } => {
                    self.scopes.truncate(scopes);
                    self.inlineds.truncate(inlineds);
                    self.inliners -= u32::from(inliner);
                }
            }
        }
    }

    /// Resolves the reference tree `t` is, if any, opens the scopes it starts and schedules its
    /// children.
    fn enter(&mut self, typer: &mut Typer, t: TNodeId, todo: &mut Vec<Step>) {
        let (scopes, inlineds) = (self.scopes.len(), self.inlineds.len());
        let mut inliner = false;
        let mut children = typer.tpd.children(t).to_vec();
        children.extend(typer.tpd.evidence(t));
        children.extend(typer.tpd.adapted(t));
        match typer.tpd.tree(t).clone() {
            T::Ident { name } => {
                let name = typer.text(name.name).to_owned();
                self.ident(typer, t, &name);
            }
            T::Select { qualifier, name } => {
                let name = typer.text(name.name).to_owned();
                self.select(typer, t, qualifier, &name);
            }
            T::TypeTree { inferred } => self.type_tree(typer, t, inferred),
            T::Apply { fun, args } => self.comparison(typer, fun, args),
            T::Match { selector: None, .. } => self.resolve_compiletime(typer, SUMMON_FROM),
            T::This { .. } | T::Super { .. } | T::ImportSelector { .. } => return,
            T::Import { expr, selectors, export } => {
                self.import(typer, t, (expr, selectors), export, todo);
                return;
            }
            T::Inlined { call, bindings, expansion } => {
                if let Some(call) = call.filter(|&c| self.calls.insert(c)) {
                    todo.push(Step::Enter(call));
                }
                if call.is_some() {
                    self.inlineds.push(typer.tpd.span(t));
                }
                children = typer.tpd.items(bindings).to_vec();
                children.push(expansion);
            }
            T::SingletonTypeTree { reference } if self.is_module_self(typer, reference) => return,
            T::PackageDef { pid, .. } => self.scopes.extend(typer.tpd.sym(pid).map(Scope::Owner)),
            T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } => {
                inliner = self.definition(typer, t, &mut children)
            }
            _ => {}
        }
        self.inliners += u32::from(inliner);
        todo.push(Step::Leave { scopes, inlineds, inliner });
        todo.extend(children.into_iter().rev().map(Step::Enter));
    }

    /// Schedules import `t` of `expr` with `selectors`: its path, the bounds of its `given`
    /// selectors and, unless it is an export, the opening of its scope.
    fn import(
        &mut self,
        typer: &mut Typer,
        t: TNodeId,
        (expr, selectors): (TNodeId, List),
        export: bool,
        todo: &mut Vec<Step>,
    ) {
        if !export {
            todo.push(Step::Import(t));
        }
        let bounds = typer.tpd.items(selectors).iter().filter_map(|&s| match *typer.tpd.tree(s) {
            T::ImportSelector { bound, .. } => bound,
            _ => None,
        });
        todo.extend(bounds.collect::<Vec<_>>().into_iter().map(Step::Enter));
        todo.push(Step::Enter(expr));
    }

    /// Opens the scope of definition `t` and adds its annotations and derived type classes to
    /// `children`; whether it is an inline method.
    fn definition(&mut self, typer: &mut Typer, t: TNodeId, children: &mut Vec<TNodeId>) -> bool {
        let Some(s) = typer.tpd.sym(t) else { return false };
        if typer.is_deferred_given(s) {
            self.resolve_compiletime(typer, nme::DEFERRED);
        }
        self.scopes.push(Scope::Owner(s));
        let annots = typer.tpd.annotations(s).iter().copied();
        children.extend(annots.filter(|&a| !typer.tpd.has_mark(a, Mark::InternalAnnotation)));
        children.extend(typer.tpd.derived_type_classes(s));
        matches!(typer.tpd.tree(t), T::DefDef { .. }) && typer.u.symbol(s).flags.has(INLINE)
    }

    /// Resolves identifier `t` written `name` (dotty's `transformIdent`); a synthetic one without
    /// extent, an implicit argument or conversion, also through its prefixes.
    fn ident(&mut self, typer: &mut Typer, t: TNodeId, name: &str) {
        let node = typer.tpd.get(t);
        let (span, sym) = (node.span, node.sym);
        let Some(tpe) = node.tpe else { return };
        let synthetic_point = span.exists() && span.is_synthetic() && span.start() == span.end();
        let Some(sym) = sym else {
            if let Some(class) = typer.u.class_symbol(tpe) {
                let prefix = self.import_prefix(typer, tpe);
                self.resolve_usage(typer, class, Some(name), prefix, true);
            }
            return;
        };
        let imports = self.is_user_code(span) || synthetic_point;
        if synthetic_point {
            let mut prefix = prefix_of(typer, tpe);
            for _ in 0..MAX_PREFIXES {
                let Some(p) = prefix else { break };
                let Some(class) = class_of(typer, p).filter(|&c| !is_effective_root(typer, c)) else { break };
                self.resolve_usage(typer, class, None, None, imports);
                prefix = prefix_of(typer, p);
            }
        }
        let prefix = self.import_prefix(typer, tpe);
        self.resolve_usage(typer, sym, Some(name), prefix, imports);
    }

    /// Resolves selection `t` of `name` from `qualifier` if the typer made it of an identifier,
    /// the qualifier synthetic and a stable path (dotty's `transformSelect`).
    fn select(&mut self, typer: &mut Typer, t: TNodeId, qualifier: TNodeId, name: &str) {
        let Some(sym) = typer.tpd.sym(t) else { return };
        let q = typer.tpd.get(qualifier);
        let (q_span, q_tpe) = (q.span, q.tpe);
        let Some(q_tpe) = q_tpe else { return };
        let importable = q_span.exists()
            && q_span.is_synthetic()
            && !matches!(typer.u.ty(q_tpe), Type::This(_) | Type::Super(..))
            && typer.is_stable_path(qualifier);
        let written = typer.tpd.original_name(t).map(|n| typer.text(n.name).to_owned());
        let name = written.as_deref().unwrap_or(name);
        let renamed = typer.u.symbol(sym).name != name;
        if importable || renamed {
            let name = renamed.then_some(name);
            self.resolve_usage(typer, sym, name, Some(q_tpe), true);
        }
    }

    /// Resolves the `CanEqual` of comparison `fun(args)`, `left == right` or `left != right`.
    fn comparison(&mut self, typer: &mut Typer, fun: TNodeId, args: List) {
        let T::Select { qualifier, name } = *typer.tpd.tree(fun) else { return };
        let [right] = *typer.tpd.items(args) else { return };
        if !matches!(typer.text(name.name), nme::EQ | nme::NE) {
            return;
        }
        let (Some(left), Some(right)) = (typer.tpd.get(qualifier).tpe, typer.tpd.get(right).tpe) else {
            return;
        };
        self.resolve_can_equal(typer, left, right);
    }

    /// Resolves a use of `scala.compiletime.name`, which the typed trees of `summonFrom` and of
    /// a deferred given leave out.
    fn resolve_compiletime(&mut self, typer: &mut Typer, name: &str) {
        let Some(p) = typer.u.package(COMPILETIME) else { return };
        for s in typer.package_members(p, name) {
            self.resolve_usage(typer, s, None, None, true);
        }
    }

    /// Resolves the annotation of type tree `t`, the type of a written one otherwise (dotty's
    /// `transformTypeTree`).
    fn type_tree(&mut self, typer: &mut Typer, t: TNodeId, inferred: bool) {
        let Some(tpe) = typer.tpd.get(t).tpe else { return };
        if let Some(annot) = typer.tpd.tpt_annotation(t) {
            self.walk(typer, annot);
            return;
        }
        if let Type::Annotated(_, annot) = *typer.u.ty(tpe) {
            if let Some(s) = typer.u.class_symbol(annot) {
                let name = typer.u.symbol(s).name.clone();
                self.resolve_usage(typer, s, Some(&name), None, true);
            }
            return;
        }
        if inferred {
            return;
        }
        if let Some(s) = type_symbol(typer, tpe) {
            let written = typer.tpd.original_name(t).map(|n| typer.text(n.name).to_owned());
            let name = written.unwrap_or_else(|| typer.u.symbol(s).name.clone());
            self.resolve_usage(typer, s, Some(&name), None, true);
        }
    }

    /// Whether `reference`, of a singleton type tree, is the object whose class is the innermost
    /// definition: the self type of an object.
    fn is_module_self(&mut self, typer: &mut Typer, reference: TNodeId) -> bool {
        let Some(Scope::Owner(owner)) = self.scopes.iter().rev().find(|s| matches!(s, Scope::Owner(_)))
        else {
            return false;
        };
        let module = typer.tpd.sym(reference);
        module.and_then(|m| typer.u.module_class(m)) == Some(*owner)
    }

    /// Whether a tree at `span` is the user's code: outside inline expansions, or inside the
    /// call of one (an argument).
    pub fn is_user_code(&self, span: Span) -> bool {
        self.inlineds.is_empty() || self.inlineds.iter().any(|&call| call.contains(span))
    }

    /// The prefix a reference of type `tpe` is imported from, a package object's package
    /// (dotty's `importPrefix.skipPackageObject`).
    fn import_prefix(&self, typer: &mut Typer, tpe: TypeId) -> Option<TypeId> {
        let prefix = prefix_of(typer, tpe)?;
        match class_of(typer, prefix) {
            Some(c) if typer.u.is_package_object(c) => prefix_of(typer, prefix),
            _ => Some(prefix),
        }
    }
}
