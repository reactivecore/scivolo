// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/AddLocalJSFakeNews.scala
//! The JS class values of local JS classes made explicit (dotty's `ExplicitJSClasses`, step (C),
//! and `AddLocalJSFakeNews`).

use super::constructor_of::{constructor_of, runtime_method};
use super::explicit_classes::{class_literal, js_class_of, static_parent};
use crate::definitions::{symbol, type_ref};
use crate::phases::array_wraps::array_of;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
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
/// (dotty's `transformTypeDef` and `AddLocalJSFakeNews`). Refuses a generic local JS class and
/// one extending a nested JS class.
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
                let (local, def) = class_value_def(l, c, (stat, &mut locals.fake_news))?;
                locals.values.push(LocalClassValue { class: c, local, def: stat });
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

/// Tells whether `c` is a local JS class: a JS class, not a trait or an object, of a method or a
/// value.
pub fn is_local_js_class(l: &mut Lower, c: SymbolId) -> bool {
    l.u.in_method_or_value(c) && js_class_of(l, c) && !l.is_anonymous_class(c)
}

/// Generates the local holding the JS class value of local JS class `c` of definition `def`, at
/// the end of it, its fake `new`s added to `fakes`.
fn class_value_def(
    l: &mut Lower,
    c: SymbolId,
    (def, fakes): (TNodeId, &mut Vec<TNodeId>),
) -> Result<(SymbolId, TNodeId)> {
    let at = l.tpd.span(def);
    let parent = static_parent(l, def)?;
    if !l.u.type_params(c).is_empty() {
        return unsupported(at, "a generic local JS class on Scala.js");
    }
    let owner = l.u.symbol(c).owner.expect("a local class's owner");
    let base = format!("{}{JS_CLASS_LOCAL_SUFFIX}", l.u.symbol(c).name);
    let name = l.fresh_name(c, &base);
    let local = l.u.define(symbol(&name, Kind::Val, owner, Flags::default()));
    let any_ref = l.u.class_ref(tasty::defn::OBJECT);
    l.u.set_info(local, any_ref);

    let class_tpe = type_ref(l.u, c);
    let class_value = class_literal(l, class_tpe);
    let parent_tpe = type_ref(l.u, parent);
    let parent_value = constructor_of(l, parent_tpe);
    let fake_news = fake_news(l, c, class_tpe, fakes);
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
