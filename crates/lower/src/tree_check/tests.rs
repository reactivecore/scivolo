use super::check;
use syntax::ast::{Span, TName};
use syntax::names::Names;
use tasty::tags::{LAZY, OBJECT};
use tasty::{Flags, Kind, Symbol, SymbolId, Universe};
use typer::tpd::{TNodeId, Tpd, Tree};

/// A universe with package `p` in the root package, the trees of a unit and the names of its
/// definitions.
struct Unit {
    u: Universe,
    tpd: Tpd,
    names: Names,
    root: SymbolId,
    package: SymbolId,
}

impl Unit {
    fn new() -> Unit {
        let mut u = Universe::empty();
        let root = u.root();
        let package = define(&mut u, "p", Kind::Package, Some(root));
        Unit { u, tpd: Tpd::default(), names: Names::default(), root, package }
    }

    fn sym(&mut self, name: &str, kind: Kind, owner: SymbolId) -> SymbolId {
        define(&mut self.u, name, kind, Some(owner))
    }

    fn node(&mut self, tree: Tree, sym: Option<SymbolId>) -> TNodeId {
        self.tpd.node(tree, Span::NONE, None, sym)
    }

    fn leaf(&mut self) -> TNodeId {
        self.node(Tree::TypeTree { inferred: true }, None)
    }

    fn name(&mut self, s: SymbolId) -> TName {
        let name = self.u.symbol(s).name.clone();
        TName { name: self.names.intern(&name), is_type: false }
    }

    fn val_def(&mut self, s: SymbolId, rhs: Option<TNodeId>) -> TNodeId {
        let (name, tpt) = (self.name(s), self.leaf());
        self.node(Tree::ValDef { name, tpt, rhs }, Some(s))
    }

    fn def_def(&mut self, s: SymbolId, rhs: Option<TNodeId>) -> TNodeId {
        let (name, tpt, paramss) = (self.name(s), self.leaf(), self.tpd.clauses(&[]));
        self.node(Tree::DefDef { name, paramss, tpt, rhs }, Some(s))
    }

    fn block(&mut self, stats: &[TNodeId]) -> TNodeId {
        let (stats, expr) = (self.tpd.list(stats), self.leaf());
        self.node(Tree::Block { stats, expr }, None)
    }

    /// The unit's clause `package p` with statements `stats`, and what the checker finds in it.
    fn findings(&mut self, stats: &[TNodeId]) -> Vec<String> {
        let name = self.name(self.package);
        let pid = self.node(Tree::Ident { name }, Some(self.package));
        let stats = self.tpd.list(stats);
        let unit = self.node(Tree::PackageDef { pid, stats }, None);
        check(&self.tpd, &self.u, unit, self.root).into_iter().map(|f| f.what).collect()
    }
}

fn define(u: &mut Universe, name: &str, kind: Kind, owner: Option<SymbolId>) -> SymbolId {
    let flags = Flags::default();
    let (decls, tree, target) = (Vec::new(), None, None);
    u.define(Symbol {
        name: name.into(),
        kind,
        owner,
        flags,
        target,
        is_extern: false,
        name_kind: tasty::NameKind::Simple,
        decls,
        tree,
    })
}

#[test]
fn accepts_a_method_owning_its_locals() {
    let mut unit = Unit::new();
    let m = unit.sym("m", Kind::Def, unit.package);
    let x = unit.sym("x", Kind::Val, m);
    let local = unit.val_def(x, None);
    let body = unit.block(&[local]);
    let def = unit.def_def(m, Some(body));
    assert_eq!(unit.findings(&[def]), Vec::<String>::new());
}

#[test]
fn reports_a_tree_with_two_parents() {
    let mut unit = Unit::new();
    let shared = unit.leaf();
    let (stats, expr) = (unit.tpd.list(&[shared]), shared);
    let block = unit.node(Tree::Block { stats, expr }, None);
    let m = unit.sym("m", Kind::Def, unit.package);
    let def = unit.def_def(m, Some(block));
    assert_eq!(unit.findings(&[def]), ["TypeTree has two parents: Block and Block"]);
}

#[test]
fn reports_a_local_owned_by_another_definition() {
    let mut unit = Unit::new();
    let (m, n) = (unit.sym("m", Kind::Def, unit.package), unit.sym("n", Kind::Def, unit.package));
    let x = unit.sym("x", Kind::Val, n);
    let local = unit.val_def(x, None);
    let body = unit.block(&[local]);
    let def = unit.def_def(m, Some(body));
    assert_eq!(unit.findings(&[def]), ["ValDef p.n.x is owned by p.n, expected p.m"]);
}

#[test]
fn lets_a_value_pass_its_definitions_to_its_owner_but_a_lazy_one() {
    let mut unit = Unit::new();
    let m = unit.sym("m", Kind::Def, unit.package);
    let (v, f) = (unit.sym("v", Kind::Val, m), unit.sym("f", Kind::Def, m));
    let inner = unit.def_def(f, None);
    let rhs = unit.block(&[inner]);
    let value = unit.val_def(v, Some(rhs));
    let body = unit.block(&[value]);
    let def = unit.def_def(m, Some(body));
    assert_eq!(unit.findings(&[def]), Vec::<String>::new());
    unit.u.set_flags(v, Flags::default().with(LAZY));
    assert_eq!(unit.findings(&[def]), ["DefDef p.m.f is owned by p.m, expected p.m.v"]);
    unit.u.set_flags(v, Flags::default().with(OBJECT));
    assert_eq!(unit.findings(&[def]), ["DefDef p.m.f is owned by p.m, expected p.m.v"]);
}

#[test]
fn lets_the_primary_constructor_own_the_definitions_in_parents() {
    let mut unit = Unit::new();
    let c = unit.sym("C", Kind::Class, unit.package);
    let (init, dummy) = (unit.sym("<init>", Kind::Def, c), unit.sym("<local C>", Kind::Val, c));
    let k = unit.sym("k", Kind::Val, init);
    let constr = unit.def_def(init, None);
    let local = unit.val_def(k, None);
    let arg = unit.block(&[local]);
    let (parents, body) = (unit.tpd.list(&[arg]), unit.tpd.list(&[]));
    let template = unit.node(Tree::Template { constr, parents, self_: None, body }, Some(dummy));
    let name = TName { name: unit.names.intern("C"), is_type: true };
    let class = unit.node(Tree::TypeDef { name, rhs: template }, Some(c));
    assert_eq!(unit.findings(&[class]), Vec::<String>::new());
}

#[test]
fn reports_a_class_whose_constructor_another_class_owns() {
    let mut unit = Unit::new();
    let (c, d) = (unit.sym("C", Kind::Class, unit.package), unit.sym("D", Kind::Class, unit.package));
    let init = unit.sym("<init>", Kind::Def, d);
    let constr = unit.def_def(init, None);
    let (parents, body) = (unit.tpd.list(&[]), unit.tpd.list(&[]));
    let template = unit.node(Tree::Template { constr, parents, self_: None, body }, Some(c));
    let name = TName { name: unit.names.intern("C"), is_type: true };
    let class = unit.node(Tree::TypeDef { name, rhs: template }, Some(c));
    assert_eq!(unit.findings(&[class]), ["p.D.<init> of p.C is owned by p.D"]);
}
