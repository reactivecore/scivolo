// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/AddLocalJSFakeNews.scala
//! The JS class values of local JS classes made explicit (dotty's `ExplicitJSClasses`, step (C),
//! and `AddLocalJSFakeNews`).

use super::constructor_of::runtime_method;
use super::explicit_classes::{class_literal, js_class_of, parent_value};
use crate::definitions::{symbol, type_ref};
use crate::phases::array_wraps::array_of;
use crate::phases::lazy_trees::unit;
use crate::{Lower, Result};
use names::nme;
use syntax::ast::Span;
use tasty::tags::MUTABLE;
use tasty::{Flags, Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The runtime method creating the JS class value of a local JS class.
const CREATE_LOCAL_JS_CLASS: &str = "createLocalJSClass";
/// The suffix of the fresh local holding the JS class value of a local JS class.
const JS_CLASS_LOCAL_SUFFIX: &str = "$jsclass";
/// The object of `???`, the arguments of the fake `new`s of a local JS class.
const PREDEF: &str = "scala.Predef$";
const QMARKS: &str = "???";

/// The local holding the JS class value of a local JS class.
pub struct LocalClassValue {
    pub class: SymbolId,
    pub local: SymbolId,
    /// The definition of the class.
    pub def: TNodeId,
    /// The definition of the local.
    pub value_def: TNodeId,
}

/// The locals of the JS class values of the local JS classes of a unit, and the fake `new`s of
/// their creations.
#[derive(Default)]
pub struct LocalClassValues {
    pub values: Vec<LocalClassValue>,
    pub fake_news: Vec<TNodeId>,
}

/// Adds after each local JS class `C` of unit `root` the local
/// `val C$jsclassN = runtime.createLocalJSClass(classOf[C], js.constructorOf[Parent], fakeNews)`,
/// `fakeNews` an array of a `new C(???, …)` per constructor, whose captures lambda lifting adds
/// (dotty's `transformTypeDef` and `AddLocalJSFakeNews`). Refuses one extending a local JS class
/// of another scope.
pub fn add_locals(l: &mut Lower, root: TNodeId) -> Result<LocalClassValues> {
    let blocks = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::Block { stats, .. } = *l.tpd.tree(t) {
            out.push((t, stats));
        }
        out
    });
    let mut locals = LocalClassValues::default();
    for (block, stats) in blocks {
        let stats = l.tpd.items(stats).to_vec();
        let mut out = Vec::with_capacity(stats.len());
        for stat in stats.iter().copied() {
            out.push(stat);
            let Some(c) = l.tpd.sym(stat).filter(|&c| is_local_js_class(l, c)) else { continue };
            if matches!(l.tpd.tree(stat), Tree::TypeDef { .. }) {
                let (local, def) = class_value_def(l, c, stat, &mut locals)?;
                locals.values.push(LocalClassValue { class: c, local, def: stat, value_def: def });
                out.push(def);
            }
        }
        if out.len() != stats.len() {
            let Tree::Block { expr, .. } = *l.tpd.tree(block) else { unreachable!("a block") };
            let stats = l.tpd.list(&out);
            l.tpd.get_mut(block).tree = Tree::Block { stats, expr };
        }
    }
    Ok(locals)
}

/// Declares each local of `locals` that its class refers to, by a `new`, a `js.constructorOf` or
/// a type test in its body, as a `var`, `null` before the class and assigned after it (dotty's
/// `transformTypeDef` of a class whose value is referenced in it).
pub fn declare_self_referring(l: &mut Lower, root: TNodeId, locals: &LocalClassValues) {
    for v in &locals.values {
        let refers = |found: bool, t: TNodeId| {
            found || matches!(l.tpd.tree(t), Tree::Ident { .. }) && l.tpd.sym(t) == Some(v.local)
        };
        if l.tpd.fold(false, v.def, &mut |found, t| refers(found, t)) {
            declare_before_class(l, root, v);
        }
    }
}

/// Declares the local of JS class value `v` of unit `root` as a `var`, `null` before its class
/// and assigned after it.
fn declare_before_class(l: &mut Lower, root: TNodeId, v: &LocalClassValue) {
    let Tree::ValDef { tpt, rhs: Some(rhs), .. } = *l.tpd.tree(v.value_def) else { unreachable!("a value") };
    let block = l.tpd.fold(None, root, &mut |found, t| match *l.tpd.tree(t) {
        Tree::Block { stats, expr } if l.tpd.items(stats).contains(&v.def) => Some((t, stats, expr)),
        _ => found,
    });
    let Some((block, stats, expr)) = block else { unreachable!("a local class's block") };
    let flags = l.u.symbol(v.local).flags.with(MUTABLE);
    l.u.set_flags(v.local, flags);

    let (class_span, span) = (l.tpd.span(v.def), l.tpd.span(v.value_def));
    let class_span = Span::new(class_span.start(), class_span.end(), class_span.start());
    let null = l.null_literal(class_span);
    let var = l.build().val_def(v.local, tpt, Some(null), class_span);
    let lhs = l.ident(v.local, span);
    let unit = unit(l);
    let assign = l.tpd.node(Tree::Assign { lhs, rhs }, span, Some(unit), None);
    let mut out = Vec::new();
    for &stat in l.tpd.items(stats) {
        match stat {
            s if s == v.def => out.extend([var, s, assign]),
            s if s == v.value_def => {}
            s => out.push(s),
        }
    }
    let stats = l.tpd.list(&out);
    l.tpd.get_mut(block).tree = Tree::Block { stats, expr };
}

/// Tells whether `c` is a local JS class: a JS class, not a trait or an object, of a method or a
/// value.
pub fn is_local_js_class(l: &mut Lower, c: SymbolId) -> bool {
    l.u.in_method_or_value(c) && js_class_of(l, c) && !l.is_anonymous_class(c)
}

/// Generates the local holding the JS class value of local JS class `c` of definition `def`, at
/// the end of it, its superclass's among `locals` if local, its fake `new`s added to them.
fn class_value_def(
    l: &mut Lower,
    c: SymbolId,
    def: TNodeId,
    locals: &mut LocalClassValues,
) -> Result<(SymbolId, TNodeId)> {
    let at = l.tpd.span(def);
    let parent_value = parent_value(l, def, &locals.values)?;
    let owner = l.u.symbol(c).owner.expect("a local class's owner");
    let base = format!("{}{JS_CLASS_LOCAL_SUFFIX}", l.u.symbol(c).name);
    let name = l.fresh_name(c, &base);
    let local = l.u.define(symbol(&name, Kind::Val, owner, Flags::default()));
    l.js_class_local_coords.insert(local, at);
    let any_ref = l.u.class_ref(tasty::defn::OBJECT);
    l.u.set_info(local, any_ref);

    let class_tpe = type_ref(l.u, c);
    let class_value = class_literal(l, class_tpe);
    let fake_news = fake_news(l, c, class_tpe, &mut locals.fake_news);
    let create = runtime_method(l, CREATE_LOCAL_JS_CLASS);
    let rhs = l.static_call(create, &[class_value, parent_value, fake_news]);
    let span = Span::at(at.end());
    let rhs = l.with_span(rhs, span);
    let tpt = l.type_tree(any_ref, Span::NONE);
    Ok((local, l.build().val_def(local, tpt, Some(rhs), span)))
}

/// Builds the array of a `new` of class `c` of type `tpe` per constructor, in their order, each
/// of `???` arguments (dotty's `fakeNew`), each added to `fakes`.
fn fake_news(l: &mut Lower, c: SymbolId, tpe: TypeId, fakes: &mut Vec<TNodeId>) -> TNodeId {
    let predef = l.u.class_of_binary_name(PREDEF).expect("scala.Predef");
    let qmarks = l.u.decls_named(predef, QMARKS)[0];
    let mut news = Vec::new();
    for ctor in l.u.decls_named(c, nme::CONSTRUCTOR) {
        let info = l.u.info(ctor);
        let arity = l.u.param_clauses(info).first().map_or(0, |(_, ps)| ps.len());
        let args: Vec<TNodeId> = (0..arity).map(|_| l.static_call(qmarks, &[])).collect();
        let new = l.new_(c, Span::NONE);
        let fun = l.select(new, ctor, Span::NONE);
        news.push(l.apply(fun, &args, tpe, Span::NONE));
    }
    fakes.extend_from_slice(&news);
    let object = l.u.class_ref(tasty::defn::OBJECT);
    let elemtpt = l.type_tree(object, Span::NONE);
    let array = array_of(l, object);
    let elems = l.tpd.list(&news);
    l.tpd.node(Tree::SeqLiteral { elems, elemtpt }, Span::NONE, Some(array), None)
}
