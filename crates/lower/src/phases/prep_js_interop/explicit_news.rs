// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//! The `new`s of inner JS classes given their JS class values (dotty's `ExplicitJSClasses`,
//! step (E) and `genJSConstructorOf` of an inner class).

use super::constructor_of::{constructor_of, runtime_method};
use super::explicit_classes::{JS_CLASS_FIELD_SUFFIX, is_inner_js_class};
use super::explicit_locals::LocalClassValues;
use super::is_js_type;
use crate::definitions::type_ref;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The runtime method giving the backend the JS class value of a `new`.
const WITH_CONTEXTUAL_JS_CLASS_VALUE: &str = "withContextualJSClassValue";

/// Wraps each `new p.C(args)` of an inner JS class `C` of unit `root` in
/// `withContextualJSClassValue(p.C$jsname, new p.C(args))`, and each of a local JS class of
/// `locals`, each with the local holding its value, in that of its local (dotty's
/// `transformApply`), the value at the start of the `new`; not a superclass's constructor call.
/// Refuses a prefix that is no path and
/// a `new` of a local JS class in its own definition or a fake `new` of it.
pub fn wrap_news(l: &mut Lower, root: TNodeId, locals: &LocalClassValues) -> Result<()> {
    let news = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::Apply { fun, .. } = *l.tpd.tree(t)
            && let Some(new) = new_of(l, fun)
        {
            out.push((t, fun, new));
        }
        out
    });
    let mut skipped: Vec<TNodeId> = news.iter().map(|&(_, fun, _)| fun).collect();
    skipped.extend(locals.fake_news.iter().copied());
    skipped.extend(l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::Template { parents, .. } = *l.tpd.tree(t) {
            out.extend(l.tpd.items(parents).iter().copied());
        }
        out
    }));
    let wrapped = news.into_iter().filter(|(t, ..)| !skipped.contains(t));
    for (t, _, new) in wrapped.collect::<Vec<_>>() {
        let class_tpe = l.tpd.tpe(new);
        let Some(class) = l.class_of(class_tpe) else { continue };
        let at = l.tpd.span(t);
        let start = Span::new(at.start(), at.end(), at.start());
        let value = match locals.values.iter().find(|v| v.class == class) {
            Some(v) => {
                let (local, def) = (v.local, v.def);
                if l.tpd.fold(false, def, &mut |found, n| found || n == t) {
                    return unsupported(at, "a `new` of a local JS class in itself on Scala.js");
                }
                l.ident(local, start)
            }
            None if is_inner_js_class(l, class) => match js_class_value(l, class_tpe, class, start) {
                Some(value) => value,
                None => {
                    return unsupported(at, "a `new` of an inner JS class of no stable prefix on Scala.js");
                }
            },
            None if is_nested_js_object(l, class) => {
                let parent_tpe = l.u.parents(class).first().copied().expect("a parent");
                let parent = l.class_of(parent_tpe).expect("a parent class");
                if l.u.symbol(class).owner.is_some_and(|o| is_js_type(l, o)) {
                    return unsupported(at, "a nested JS object in a JS type on Scala.js");
                }
                match nested_class_value(l, parent_tpe, locals, start) {
                    Some(value) => value,
                    None if is_inner_js_class(l, parent) || l.u.is_local(parent) => {
                        return unsupported(
                            at,
                            "a nested JS object extending a JS class of no stable prefix",
                        );
                    }
                    None => {
                        let parent_tpe = type_ref(l.u, parent);
                        let value = constructor_of(l, parent_tpe);
                        l.with_span(value, start)
                    }
                }
            }
            None => continue,
        };
        wrap(l, t, value);
    }
    Ok(())
}

/// Tells whether class `c` is a nested JS object: the class of a JS object of a class or a
/// method, or an anonymous JS class (dotty's `isConsideredAnObject`).
fn is_nested_js_object(l: &mut Lower, c: SymbolId) -> bool {
    let owner = l.u.symbol(c).owner.expect("a class's owner");
    let nested = l.u.in_method_or_value(c) || l.u.is_class(owner) && !l.u.is_static_owner(owner);
    let object = l.u.is_module_class(c) || l.is_anonymous_class(c) && !l.u.is_trait(c);
    object && nested && is_js_type(l, c)
}

/// Finds the `New` of call `fun` of a constructor, through its applications.
fn new_of(l: &Lower, mut fun: TNodeId) -> Option<TNodeId> {
    loop {
        match *l.tpd.tree(fun) {
            Tree::Apply { fun: f, .. } | Tree::TypeApply { fun: f, .. } => fun = f,
            Tree::Select { qualifier, .. } if matches!(l.tpd.tree(qualifier), Tree::New { .. }) => {
                return l.tpd.sym(fun).filter(|&m| l.u.symbol(m).name == nme::CONSTRUCTOR).map(|_| qualifier);
            }
            _ => return None,
        }
    }
}

/// Builds `p.C$jsname` at `span` of inner JS class `class` of type `tpe` with prefix `p`, if `p`
/// is a path.
pub fn js_class_value(l: &mut Lower, tpe: TypeId, class: SymbolId, span: Span) -> Option<TNodeId> {
    let prefix = prefix_of(l, tpe)?;
    let path = path_tree(l, prefix, span)?;
    let owner = l.u.symbol(class).owner.expect("a class's owner");
    let name = format!("{}{JS_CLASS_FIELD_SUFFIX}", l.u.symbol(class).name);
    let field = l.u.decls_named(owner, name.as_str()).first().copied()?;
    Some(l.select(path, field, span))
}

/// Builds at `span` the JS class value of class type `tpe` if it is an inner or local JS class
/// (dotty's `genJSConstructorOf`): its field in its prefix, its local among `locals`.
pub fn nested_class_value(
    l: &mut Lower,
    tpe: TypeId,
    locals: &LocalClassValues,
    span: Span,
) -> Option<TNodeId> {
    let class = l.class_of(tpe)?;
    if let Some(v) = locals.values.iter().find(|v| v.class == class) {
        return Some(l.ident(v.local, span));
    }
    is_inner_js_class(l, class).then(|| js_class_value(l, tpe, class, span)).flatten()
}

/// The prefix of class type `t`.
fn prefix_of(l: &mut Lower, t: TypeId) -> Option<TypeId> {
    match *l.u.ty(t) {
        Type::Sym(prefix, _) => prefix,
        Type::TypeRef(prefix, _) => Some(prefix),
        Type::Applied(tycon, _) => prefix_of(l, tycon),
        _ => None,
    }
}

/// Builds the tree of path `t` at `span`: `C.this` or a stable reference.
fn path_tree(l: &mut Lower, t: TypeId, span: Span) -> Option<TNodeId> {
    match *l.u.ty(t) {
        Type::This(c) => {
            let class = l.u.class_symbol(c)?;
            Some(l.this(class, span))
        }
        Type::Sym(prefix, s) if l.u.symbol(s).kind.is_term() => {
            let qual = prefix.filter(|&p| !is_package_prefix(l, p));
            match qual {
                Some(p) if !l.u.is_local(s) => {
                    let qual = path_tree(l, p, span)?;
                    Some(l.select(qual, s, span))
                }
                _ => Some(l.ident(s, span)),
            }
        }
        _ => None,
    }
}

/// Tells whether prefix `t` is none or a package, also as `p.this`.
fn is_package_prefix(l: &Lower, t: TypeId) -> bool {
    match *l.u.ty(t) {
        Type::NoPrefix | Type::Package(_) => true,
        Type::This(c) => matches!(l.u.ty(c), Type::Package(_)),
        _ => false,
    }
}

/// Makes call `t` of a constructor `withContextualJSClassValue[T](value, t)`.
pub fn wrap(l: &mut Lower, t: TNodeId, value: TNodeId) {
    let node = l.tpd.get(t);
    let (tree, span, tpe, sym) = (node.tree.clone(), node.span, node.tpe, node.sym);
    let copy = l.tpd.node(tree, span, tpe, sym);
    let tpe = tpe.expect("a typed call");
    let m = runtime_method(l, WITH_CONTEXTUAL_JS_CLASS_VALUE);
    let info = l.u.info(m);
    let Type::Poly { binder, params, result } = *l.u.ty(info) else { unreachable!("a polymorphic method") };
    let names: Vec<_> = l.u.params_of(params).iter().map(|&(n, _)| n).collect();
    let method = l.u.subst(result, binder, &names, &[tpe]);
    let fun = l.ident(m, Span::NONE);
    let targ = l.type_tree(tpe, Span::NONE);
    let fun = l.build().type_apply(fun, &[targ], method, Span::NONE);
    let wrapped = l.apply(fun, &[value, copy], tpe, span);
    l.copy_node(t, wrapped);
}
