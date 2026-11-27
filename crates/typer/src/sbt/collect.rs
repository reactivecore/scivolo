// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractDependencies.scala
//   compiler/src/dotty/tools/dotc/transform/Inlining.scala

use super::recorder::{enclosing_class, is_local};
use super::type_deps::referenced_symbols;
use super::zinc_names::zinc_name;
use super::{Context, ExtractDependencies};
use crate::Typer;
use crate::tpd::{List, TNodeId, Tree};
use names::nme;
use tasty::tags::{INLINE, SEALED};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The name of a `given` import selector.
const GIVEN_SELECTOR: &str = "given";

/// Which trees a walk records.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// All but the expansions of inline calls, the calls themselves recorded.
    Typed,
    /// The inline expansions only, their calls left out.
    Inlined,
}

impl ExtractDependencies {
    /// Enters the classes of file tree `f` of file `file`, and its last top-level class as the one
    /// responsible for its imports (dotty's `responsibleForImports`).
    pub fn enter_classes(&mut self, typer: &Typer, f: TNodeId, file: usize) {
        let tpd = &typer.tpd;
        let mut todo = vec![f];
        while let Some(t) = todo.pop() {
            if let (Tree::TypeDef { rhs, .. }, Some(s)) = (tpd.tree(t), tpd.sym(t))
                && matches!(tpd.tree(*rhs), Tree::Template { .. })
            {
                self.run_classes.insert(s, file);
            }
            todo.extend(tpd.children(t).iter().rev());
        }
        let mut top = vec![f];
        while let Some(t) = top.pop() {
            match (tpd.tree(t), tpd.sym(t)) {
                (Tree::TypeDef { .. }, Some(s)) => {
                    self.responsible.insert(file, s);
                }
                (Tree::PackageDef { stats, .. }, _) => top.extend(tpd.items(*stats).iter().rev()),
                _ => {}
            }
        }
    }

    /// Records the dependencies of file tree `f` of file `file` as `pass` says.
    pub fn collect(&mut self, typer: &mut Typer, f: TNodeId, file: usize, pass: Pass) {
        let root = typer.u.root();
        let mut todo = vec![(f, root, false)];
        while let Some((t, owner, inlined)) = todo.pop() {
            let start = todo.len();
            let recorded = pass == Pass::Typed || inlined;
            if recorded {
                self.record_tree(typer, t, (owner, file));
            }
            if pass == Pass::Typed {
                self.record_inline_call_args(typer, t, (owner, file));
            }
            push_children(typer, (t, owner, inlined), pass, &mut todo);
            todo[start..].reverse();
        }
    }

    /// Records what tree `t`, owned by `at.0`, depends on itself (dotty's `recordTree`).
    fn record_tree(&mut self, typer: &mut Typer, t: TNodeId, at: (SymbolId, usize)) {
        let node = typer.tpd.get(t);
        let (sym, tpe) = (node.sym, node.tpe);
        match *typer.tpd.tree(t) {
            Tree::Match { selector: Some(s), .. } => {
                let selector = typer.tpd.tpe(s);
                for s in referenced_symbols(typer.u, selector) {
                    if !ignored(typer.u, s) && typer.u.symbol(s).flags.has(SEALED) {
                        self.add_used_name(typer.u, at, zinc_name(typer.u, s), true);
                    }
                }
            }
            Tree::Import { expr, selectors, export: false } => {
                self.record_import(typer, (expr, selectors), at)
            }
            Tree::Import { expr, selectors, export: true } => {
                self.record_export(typer, (expr, selectors), at)
            }
            Tree::TypeTree { .. } => self.add_type_dependency(typer.u, at, tpe),
            Tree::Ident { .. } | Tree::Select { .. } => {
                if let Some(s) = sym {
                    self.add_member_ref(typer.u, at, s);
                }
                self.add_type_dependency(typer.u, at, tpe);
            }
            Tree::Closure { tpt: Some(tpt), .. } => {
                if let Some(c) = typer.u.class_symbol(typer.tpd.tpe(tpt)) {
                    self.add_class_dependency(typer.u, at, c, Context::LocalInheritance);
                }
            }
            Tree::Template { parents, .. } => {
                let context = inheritance_context(typer.u, at.0);
                for &p in &typer.tpd.items(parents).to_vec() {
                    if let Some(c) = typer.tpd.get(p).tpe.and_then(|t| typer.u.class_symbol(t)) {
                        self.add_class_dependency(typer.u, at, c, context);
                    }
                }
            }
            _ => {}
        }
    }

    /// Records the term and type members import `path.{selectors}` names but by a wildcard, and
    /// each name it renames one to.
    fn record_import(
        &mut self,
        typer: &mut Typer,
        (path, selectors): (TNodeId, List),
        at: (SymbolId, usize),
    ) {
        let prefix = typer.tpd.tpe(path);
        for &sel in &typer.tpd.items(selectors).to_vec() {
            let Tree::ImportSelector { imported, renamed, .. } = *typer.tpd.tree(sel) else { continue };
            let Some(name) = selector_name(typer, imported).filter(|n| !is_wildcard(n)) else { continue };
            for s in members(typer.u, prefix, &name) {
                self.add_member_ref(typer.u, at, s);
            }
            if let Some(rename) = renamed.and_then(|r| selector_name(typer, r)).filter(|r| *r != name) {
                self.add_used_name(typer.u, at, (rename, false), false);
            }
        }
    }

    /// Records a wildcard export `path.{selectors}` as an inheritance of the class of `path`:
    /// the forwarders follow the members that class adds.
    fn record_export(
        &mut self,
        typer: &mut Typer,
        (path, selectors): (TNodeId, List),
        at: (SymbolId, usize),
    ) {
        let wildcard = typer.tpd.items(selectors).iter().any(|&sel| {
            let Tree::ImportSelector { imported, .. } = *typer.tpd.tree(sel) else { return false };
            selector_name(typer, imported).is_some_and(|n| is_wildcard(&n))
        });
        let prefix = typer.u.widen(typer.tpd.tpe(path));
        if let (true, Some(dep)) = (wildcard, typer.u.class_symbol(prefix)) {
            let class = enclosing_class(typer.u, at.0).unwrap_or(at.0);
            let context = inheritance_context(typer.u, class);
            self.add_class_dependency(typer.u, at, dep, context);
        }
    }

    /// Records the classes of the type arguments of a call of an inline method as expanded by
    /// macro (dotty's `recordInlineCallArgs`).
    fn record_inline_call_args(&mut self, typer: &mut Typer, t: TNodeId, at: (SymbolId, usize)) {
        let Tree::TypeApply { fun, args } = *typer.tpd.tree(t) else { return };
        if !typer.tpd.sym(fun).is_some_and(|f| typer.u.symbol(f).flags.has(INLINE)) {
            return;
        }
        for a in typer.tpd.items(args).to_vec() {
            let Some(tpe) = typer.tpd.get(a).tpe else { continue };
            for s in referenced_symbols(typer.u, tpe) {
                if let Some(class) = dependency_class(typer.u, s) {
                    self.add_class_dependency(typer.u, at, class, Context::MacroExpansion);
                }
            }
        }
    }

    /// Records the symbols type `tpe` refers to as member references (dotty's
    /// `addTypeDependency`).
    fn add_type_dependency(&mut self, u: &mut Universe, at: (SymbolId, usize), tpe: Option<TypeId>) {
        let Some(tpe) = tpe else { return };
        for s in referenced_symbols(u, tpe) {
            self.add_member_ref(u, at, s);
        }
    }

    /// Records the name of `s` and a dependency on its class (dotty's
    /// `addMemberRefDependency`).
    fn add_member_ref(&mut self, u: &mut Universe, at: (SymbolId, usize), s: SymbolId) {
        if ignored(u, s) {
            return;
        }
        self.add_used_name(u, at, zinc_name(u, s), false);
        if let Some(class) = dependency_class(u, s) {
            self.add_class_dependency(u, at, class, Context::MemberRef);
        }
    }
}

/// Pushes the trees the walk of `pass` visits after `t`, owned by `owner` and `inlined` if inside
/// an inline expansion, onto `todo`, each with its owner and whether it is inside an expansion:
/// the call of an inline call in `Typed`, its bindings and expansion in `Inlined`; no module
/// value and no self type of an object's class outside an expansion; an import's path; else the
/// children.
fn push_children(
    typer: &Typer,
    (t, owner, inlined): (TNodeId, SymbolId, bool),
    pass: Pass,
    todo: &mut Vec<Step>,
) {
    if let Some(arg) = staged_arg(typer, t) {
        return todo.push((arg, owner, inlined));
    }
    let (tpd, u) = (&typer.tpd, &*typer.u);
    let but = |left_out: Option<TNodeId>, inlined: bool, todo: &mut Vec<Step>| {
        let children = tpd.owned_children(t, owner).filter(|&(c, _)| Some(c) != left_out);
        todo.extend(children.map(|(c, o)| (c, o, inlined)));
    };
    match *tpd.tree(t) {
        Tree::Inlined { call: Some(call), .. } if pass == Pass::Typed => todo.push((call, owner, false)),
        Tree::Inlined { call, .. } => but(call, pass == Pass::Inlined, todo),
        Tree::ValDef { .. } if !inlined && tpd.sym(t).is_some_and(|s| u.is_module(s)) => {}
        Tree::Template { self_, .. } if !inlined && u.is_module_class(owner) => but(self_, inlined, todo),
        Tree::Import { expr, .. } => todo.push((expr, owner, inlined)),
        _ => but(None, inlined, todo),
    }
}

/// The argument of call `t` of `scala.quoted.runtime.Expr.quote` or `splice`, which dotty's typed
/// tree holds as a `Quote` or `Splice` of it alone.
fn staged_arg(typer: &Typer, t: TNodeId) -> Option<TNodeId> {
    let Tree::Apply { fun, args } = *typer.tpd.tree(t) else { return None };
    let m = typer.tpd.sym(typer.tpd.meth_part(fun))?;
    let staged =
        typer.is_staging_method(m) && matches!(typer.u.symbol(m).name.as_str(), nme::QUOTE | nme::SPLICE);
    match typer.tpd.items(args) {
        &[arg] if staged => Some(arg),
        _ => None,
    }
}

/// A tree a walk visits, its owner and whether it is inside an inline expansion.
type Step = (TNodeId, SymbolId, bool);

/// The class a dependency on `s` is one on: an object's class for the object, else the class
/// `s` is or is in; none for a package or a symbol ignored.
fn dependency_class(u: &mut Universe, s: SymbolId) -> Option<SymbolId> {
    if ignored(u, s) || u.symbol(s).kind == Kind::Package {
        return None;
    }
    let class = match u.is_module(s) {
        true => u.module_class(s)?,
        false => enclosing_class(u, s)?,
    };
    (u.symbol(class).kind == Kind::Class).then_some(class)
}

/// Whether a dependency on `s` is not recorded: the root or empty package, an anonymous function
/// or class (dotty's `ignoreDependency`).
fn ignored(u: &Universe, s: SymbolId) -> bool {
    let sym = u.symbol(s);
    s == u.root()
        || sym.kind == Kind::Package && sym.name == nme::EMPTY_PACKAGE
        || sym.kind == Kind::Def && sym.name.starts_with(nme::ANON_FUN)
        || sym.kind == Kind::Class && sym.name.starts_with(nme::ANON_CLASS)
}

/// The context of the dependency of class `class` on its parents (dotty's `depContextOf`).
fn inheritance_context(u: &Universe, class: SymbolId) -> Context {
    match is_local(u, class) {
        true => Context::LocalInheritance,
        false => Context::Inheritance,
    }
}

/// The members named `name` of import path type `prefix`: a package's declarations, those of its
/// package objects among them, else the type's members.
fn members(u: &mut Universe, prefix: TypeId, name: &str) -> Vec<SymbolId> {
    match *u.ty(prefix) {
        Type::Package(p) => u.decls_named(p, name),
        _ => u.member_of_type(prefix, name),
    }
}

/// Whether import selector name `name` is a wildcard, `_` or `given` (dotty's `isWildcard`).
fn is_wildcard(name: &str) -> bool {
    matches!(name, nme::WILDCARD | GIVEN_SELECTOR | "")
}

/// The name of import selector identifier `id`.
fn selector_name(typer: &Typer, id: TNodeId) -> Option<String> {
    match *typer.tpd.tree(id) {
        Tree::Ident { name } => Some(typer.names.text(name.name).to_owned()),
        _ => None,
    }
}
