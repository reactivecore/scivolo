// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//! The JS class values of inner JS classes made explicit (dotty's `ExplicitJSClasses`, step (A)
//! of inner classes).

use super::constructor_of::{constructor_of, runtime_method};
use super::explicit_locals::{LocalClassValue, add_locals, declare_self_referring};
use super::explicit_news::{js_class_value, wrap_news};
use super::explicit_objects::{exposed_object, js_object_getter};
use super::explicit_supers::wrap_super_calls;
use super::is_js_type;
use crate::definitions::{applied, symbol, type_ref};
use crate::phases::getters::is_param_accessor;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::tags::{ARTIFACT, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The runtime method creating the JS class value of an inner JS class.
const CREATE_INNER_JS_CLASS: &str = "createInnerJSClass";
/// The suffix of the field holding the JS class value of an inner JS class.
pub const JS_CLASS_FIELD_SUFFIX: &str = "$jsname";

/// Makes the JS class values of the inner and local JS classes of unit `root` explicit (dotty's
/// `ExplicitJSClasses`): before each JS class `C` of a Scala class, a field `C$jsname` of
/// `runtime.createInnerJSClass(classOf[C], js.constructorOf[Parent])` at the end of the member
/// before; after each local one a local of its value (`add_locals`); each `new` of one wrapped
/// in `runtime.withContextualJSClassValue(value, …)`; a trait with one gets initialization.
/// Refuses a JS class in a JS class or a JS object, a generic local JS class, and a `new` of an
/// inner JS class of a prefix that is no path.
pub fn transform(l: &mut Lower, root: TNodeId) -> Result<()> {
    let templates = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Some(c) = l.tpd.sym(t).filter(|_| matches!(l.tpd.tree(t), Tree::TypeDef { .. }))
            && l.tpd.class_template(t).is_some()
        {
            out.push((t, c));
        }
        out
    });
    for (td, class) in templates {
        refuse_static_extending_inner(l, td, class)?;
        add_fields(l, td, class)?;
    }
    let locals = add_locals(l, root)?;
    wrap_news(l, root, &locals)?;
    wrap_super_calls(l, root, &locals)?;
    super::explicit_type_tests::rewrite(l, root, &locals);
    declare_self_referring(l, root, &locals);
    Ok(())
}

/// Tells whether class `c` is an inner JS class: a JS class, not a trait or an object, of a
/// class or trait.
pub fn is_inner_js_class(l: &mut Lower, c: SymbolId) -> bool {
    let owner = l.u.symbol(c).owner.expect("a class's owner");
    js_class_of(l, c) && l.u.is_class(owner) && !l.u.is_static_owner(owner)
}

/// Refuses JS class `class` of definition `td` of a package or static object extending an inner
/// JS class: `class C extends o.Inner` in an object.
fn refuse_static_extending_inner(l: &mut Lower, td: TNodeId, class: SymbolId) -> Result<()> {
    let static_ = l.u.symbol(class).owner.is_some_and(|o| l.u.is_static_owner(o));
    let parent = l.u.parents(class).first().and_then(|&p| l.class_of(p));
    match parent {
        Some(p) if static_ && js_class_of(l, class) && is_inner_js_class(l, p) => {
            unsupported(l.tpd.span(td), "a static JS class extending an inner JS class on Scala.js")
        }
        _ => Ok(()),
    }
}

/// Tells whether `c` is a JS class, not a trait or an object.
pub fn js_class_of(l: &mut Lower, c: SymbolId) -> bool {
    l.u.is_class(c) && !l.u.is_trait(c) && !l.u.is_module_class(c) && is_js_type(l, c)
}

/// Adds the `$jsname` fields of the inner JS classes of class `class` of definition `td`, each
/// before its class.
fn add_fields(l: &mut Lower, td: TNodeId, class: SymbolId) -> Result<()> {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { return Ok(()) };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return Ok(()) };
    let stats = l.tpd.items(body).to_vec();
    let mut out = Vec::with_capacity(stats.len());
    for stat in stats.iter().copied() {
        let inner = l.tpd.sym(stat).filter(|_| matches!(l.tpd.tree(stat), Tree::TypeDef { .. }));
        let static_js = l.u.is_static_module(class) && is_js_type(l, class);
        match inner {
            Some(c) if is_inner_js_class(l, c) || static_js && js_class_of(l, c) => {
                if l.u.is_trait(class) {
                    l.u.set_inits(class);
                }
                let at = insertion_point(l, &out, (constr, parents));
                out.push(js_class_field(l, (class, c), (stat, at))?);
            }
            _ => {}
        }
        if static_js && let Some(module) = exposed_object(l, stat) {
            let at = insertion_point(l, &out, (constr, parents));
            out.push(js_object_getter(l, class, (module, stat), at));
        }
        out.push(stat);
    }
    if out.len() != stats.len() {
        let body = l.tpd.list(&out);
        l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    }
    Ok(())
}

/// The position of a member added after the members `out` of a class of primary constructor
/// `constr` and `parents`: the end of the last but its parameter accessors, else of its header.
fn insertion_point(l: &Lower, out: &[TNodeId], (constr, parents): (TNodeId, typer::tpd::List)) -> Span {
    let accessor = |p: TNodeId| l.tpd.sym(p).is_some_and(|s| is_param_accessor(l, s));
    let previous = out.iter().rev().find(|&&p| !accessor(p)).map(|&p| l.tpd.span(p));
    let previous = previous.filter(|s| s.exists());
    Span::at(previous.map_or_else(|| params_end(l, constr, parents), |p| p.end()))
}

/// The end of the header of a class of primary constructor `constr` and `parents`: of its last
/// parent written, else of the constructor's parameters, past their closing parenthesis as
/// dotty's span of the constructor ends.
fn params_end(l: &Lower, constr: TNodeId, parents: typer::tpd::List) -> syntax::source::Offset {
    let end = l.tpd.span(constr).end();
    let (file, at) = l.sources.locate(end);
    let end = match file.text.as_bytes().get(at as usize) {
        Some(b')') => end + 1,
        _ => end,
    };
    let parents = l.tpd.items(parents).iter().map(|&p| l.tpd.span(p)).filter(|s| s.exists());
    parents.map(|s| s.end()).filter(|&e| e > end).max().unwrap_or(end)
}

/// Generates at `span` the field `C$jsname` of `class` holding the JS class value of its JS class
/// `inner` of definition `def`: `createInnerJSClass` of it, its constructor in a static object;
/// in a JS type, the field is exposed as the class.
fn js_class_field(
    l: &mut Lower,
    (class, inner): (SymbolId, SymbolId),
    (def, span): (TNodeId, Span),
) -> Result<TNodeId> {
    let parent_value = match l.u.is_static_module(class) {
        true => None,
        false => Some(parent_value(l, def, &[])?),
    };
    let name = format!("{}{JS_CLASS_FIELD_SUFFIX}", l.u.symbol(inner).name);
    let flags = Flags::default().with(SYNTHETIC).with(ARTIFACT);
    let field = l.u.define(symbol(&name, Kind::Val, class, flags));
    if is_js_type(l, class) {
        l.js_class_fields.insert(field, inner);
    }
    let any_ref = l.u.class_ref(tasty::defn::OBJECT);
    l.u.set_info(field, any_ref);
    let inner_tpe = type_ref(l.u, inner);
    let rhs = match parent_value {
        Some(parent_value) => {
            let class_value = class_literal(l, inner_tpe);
            let create = runtime_method(l, CREATE_INNER_JS_CLASS);
            l.static_call(create, &[class_value, parent_value])
        }
        None => constructor_of(l, inner_tpe),
    };
    let rhs = l.with_span(rhs, span);
    let tpt = l.type_tree(any_ref, Span::NONE);
    Ok(l.build().val_def(field, tpt, Some(rhs), span))
}

/// Builds the JS class value of the superclass of class definition `def` (dotty's
/// `genJSConstructorOf` of `extractSuperTypeConstructor`): of an inner JS class its field in its
/// prefix, of a local one its local among `locals`, else its constructor. Refuses an inner JS
/// class of no stable prefix and a local one without local.
pub fn parent_value(l: &mut Lower, def: TNodeId, locals: &[LocalClassValue]) -> Result<TNodeId> {
    let template = l.tpd.class_template(def).expect("a class template");
    let parent = l.tpd.items(template.parents)[0];
    let parent_tpe = l.tpd.tpe(parent);
    let parent_class = l.class_of(parent_tpe).expect("a parent class");
    if let Some(v) = locals.iter().find(|v| v.class == parent_class) {
        return Ok(l.ident(v.local, Span::NONE));
    }
    if is_inner_js_class(l, parent_class) {
        return match js_class_value(l, parent_tpe, parent_class, Span::NONE) {
            Some(value) => Ok(value),
            None => {
                unsupported(l.tpd.span(def), "a JS class extending an inner JS class of no stable prefix")
            }
        };
    }
    if l.u.is_local(parent_class) {
        return unsupported(l.tpd.span(def), "a JS class extending a local JS class of another scope");
    }
    let parent_tpe = type_ref(l.u, parent_class);
    Ok(constructor_of(l, parent_tpe))
}

/// `classOf[tpe]`, without span.
pub fn class_literal(l: &mut Lower, tpe: TypeId) -> TNodeId {
    let class = l.u.class_ref(tasty::defn::CLASS);
    let class = l.u.class_symbol(class).expect("java.lang.Class");
    let class = applied(l.u, class, vec![tpe]);
    l.tpd.node(Tree::ClassLiteral { tpe }, Span::NONE, Some(class), None)
}
