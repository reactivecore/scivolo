// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/core/Annotations.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The children of sealed classes (dotty's `children`) and the `@Child` annotations dotty's
//! `Namer` gives them (`addChild`, `Annotation.Child`), for their TASTy.

use super::{Refusal, Typer};
use crate::defn::type_ref;
use crate::sealed;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::defn::{CHILD, EXPERIMENTAL, SOURCE_FILE};
use tasty::tags::{ENUM, SEALED};
use tasty::{Kind, SymbolId, Universe};

impl Typer<'_> {
    /// Collects the annotation trees of each definition for its TASTy: a sealed class under
    /// `root` gets `@Child[C]()` for each child `C` after the annotations `PostTyper` adds and
    /// before its own, the children last defined first, the class itself for a child local to a
    /// method or anonymous.
    pub fn with_child_annotations(
        &mut self,
        root: TNodeId,
    ) -> Result<FxHashMap<SymbolId, Vec<TNodeId>>, Refusal> {
        let mut out = self.syms.annotations.clone();
        self.add_child_annotations(root, &mut out)?;
        Ok(out)
    }

    /// Records the annotation trees of the sealed classes defined in quotes, as
    /// `with_child_annotations` gives them, for the quotes' TASTy, once for a quote within a
    /// quote; `Err` with the span of the quote whose sealed classes are not supported.
    pub fn record_quote_child_annotations(&mut self) -> Result<(), (Span, &'static str)> {
        for body in std::mem::take(&mut self.quote_bodies) {
            let mut out = FxHashMap::default();
            self.add_child_annotations(body, &mut out).map_err(|what| (self.tpd.span(body), what.text))?;
            for (s, annots) in out {
                if self.tpd.quote_annotations(s).is_none() {
                    self.tpd.set_quote_annotations(s, annots);
                }
            }
        }
        Ok(())
    }

    /// Gives each sealed class under `root` its annotation trees in `out`, else its own, with
    /// `@Child` annotations as `with_child_annotations` describes.
    fn add_child_annotations(
        &mut self,
        root: TNodeId,
        out: &mut FxHashMap<SymbolId, Vec<TNodeId>>,
    ) -> Result<(), Refusal> {
        let mut todo = vec![root];
        while let Some(t) = todo.pop() {
            todo.extend(self.tpd.children(t).iter().rev());
            let Some(s) = self.tpd.sym(t).filter(|_| matches!(self.tpd.tree(t), T::TypeDef { .. })) else {
                continue;
            };
            if !self.u.is_class(s) || !self.u.symbol(s).flags.has(SEALED) {
                continue;
            }
            let annots = out.entry(s).or_insert_with(|| self.tpd.annotations(s).to_vec());
            let added_later = annots
                .iter()
                .take_while(|&&a| {
                    if self.tpd.is_internal_annotation(a) {
                        return true;
                    }
                    let class = self.u.class_symbol(self.tpd.tpe(a)).map(|c| self.u.full_name(c));
                    class.as_deref() == Some(SOURCE_FILE)
                        || class.as_deref() == Some(EXPERIMENTAL) && !self.tpd.span(a).exists()
                })
                .count();
            let at = Span::at(self.tpd.span(t).point());
            let mut children = Vec::new();
            for (i, c) in self.sealed_children(s)?.into_iter().enumerate() {
                let child = if is_accessible_child(self.u, c, s) { c } else { s };
                let class = self.u.module_class(child).unwrap_or(child);
                let start = self.syms.def_trees.get(&class).map(|&n| self.ast.span(n).start());
                if !children.iter().any(|&(_, k)| k == child) {
                    children.push(((start, i), child));
                }
            }
            children.sort_by_key(|&(start, _)| std::cmp::Reverse(start));
            let trees: Vec<TNodeId> =
                children.into_iter().map(|(_, c)| child_annotation(self, c, at)).collect::<Result<_, _>>()?;
            out.get_mut(&s).expect("the entry made above").splice(added_later..added_later, trees);
        }
        Ok(())
    }

    /// Lists the direct subclasses of sealed class or trait `s` in the order of their
    /// definitions, an object by its value; for an enum, its cases. For a sealed class of the
    /// library, the children its TASTy names. For the copy of a local sealed class an inlined
    /// call made, the copies of the original's children, in their order (`check_copied_sums`
    /// refuses the mirrors of copies that lost children).
    pub fn sealed_children(&mut self, s: SymbolId) -> Result<Vec<SymbolId>, Refusal> {
        if self.u.symbol(s).flags.has(ENUM) {
            return Ok(sealed::enum_cases(self.u, s));
        }
        let Some(&def) = self.syms.def_trees.get(&s) else {
            let Some(types) = self.u.decoded_children(s) else {
                return self
                    .typed_tree_children(s)
                    .ok_or(Refusal::gap("sum Mirror of a sealed class without TASTy"));
            };
            return types
                .into_iter()
                .map(|t| self.referenced(t).ok_or(Refusal::gap("sealed child outside the subset")))
                .collect();
        };
        let file = self.file_of(self.ast.span(def));
        let defs: Vec<(SymbolId, syntax::ast::NodeId)> =
            self.syms.def_trees.iter().map(|(&k, &v)| (k, v)).collect();
        let mut classes = Vec::new();
        for (c, node) in defs {
            let span = self.ast.span(node);
            if self.u.symbol(c).kind == Kind::Class && self.file_of(span) == file {
                self.complete(c);
                classes.push((span.start(), c));
            }
        }
        Ok(sealed::direct_children(self.u, s, &classes))
    }

    /// Lists the children of sealed class `s` that only a typed tree defines, a copy an inlined
    /// call or a quote made: the classes typed trees define with `s` as a parent, in the order of
    /// their trees; `None` if no typed tree defines `s`.
    fn typed_tree_children(&mut self, s: SymbolId) -> Option<Vec<SymbolId>> {
        let mut classes = Vec::new();
        let mut defined = false;
        for i in 0..self.tpd.len() {
            let t = TNodeId::new(i);
            let Some(c) = self.tpd.sym(t).filter(|_| matches!(self.tpd.tree(t), T::TypeDef { .. })) else {
                continue;
            };
            if self.u.is_class(c) {
                defined |= c == s;
                classes.push((i as u32, c));
            }
        }
        defined.then(|| sealed::direct_children(self.u, s, &classes))
    }
}

/// Whether child `c` of sealed class `parent` is neither anonymous nor local to a term the
/// parent is not (dotty's `isInaccessibleChildOf`).
fn is_accessible_child(u: &Universe, c: SymbolId, parent: SymbolId) -> bool {
    let is_type = |s: SymbolId| u.symbol(s).kind.is_type() && u.symbol(s).kind != Kind::Package;
    let owner = |s: SymbolId| u.symbol(s).owner;
    let mut base = owner(parent);
    while let Some(b) = base.filter(|&b| is_type(b)) {
        base = owner(b);
    }
    let mut s = owner(c);
    while let Some(o) = s {
        if Some(o) == base || u.symbol(o).kind == Kind::Package {
            return !u.symbol(c).name.starts_with(nme::ANON_CLASS);
        }
        s = owner(o).filter(|_| is_type(o));
    }
    false
}

/// `new Child[c.type]()` of object or value `c`, `new Child[c]()` of class `c`, at `at`.
fn child_annotation(t: &mut Typer, c: SymbolId, at: Span) -> Result<TNodeId, Refusal> {
    let (pkg, name) = CHILD.rsplit_once('.').expect("a qualified name");
    let package = t.u.package(pkg).ok_or(Refusal::gap("scala.annotation.internal missing"))?;
    let classes = t.u.decls_named(package, name);
    let class = classes.into_iter().find(|&s| t.u.is_class(s)).ok_or(Refusal::gap("Child missing"))?;
    let ctor = t.u.decls_named(class, nme::CONSTRUCTOR).into_iter().next();
    let ctor = ctor.ok_or(Refusal::gap("Child without a constructor"))?;
    let tycon = type_ref(t.u, class);
    let child = type_ref(t.u, c);
    let applied = t.u.intern_applied(tycon, &[child]);
    let tpt = t.type_tree(tycon, at, false);
    let new = t.tpd.node(T::New { tpt }, at, Some(tycon), None);
    let select = t.build().select(new, ctor, at);
    let arg = t.type_tree(child, at, false);
    let targs = t.build().type_apply(select, &[arg], applied, at);
    Ok(t.build().apply(targs, &[], applied, at))
}
