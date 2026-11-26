//! The class trees of Java interfaces read from class files whose members have no code, as
//! `org.scalatest.compatible.Assertion` of a Java-only jar, for the lowering to give their NIR.

use crate::definitions::symbol;
use names::nme;
use syntax::ast::{Span, TName};
use syntax::names::Names;
use tasty::{Flags, Kind, SymbolId, Universe};
use typer::tpd::{Build, TNodeId, Tpd, Tree as T};

/// Builds `package p { trait I { def <init>(): Unit; def m(x: A): B; .. } }` for the Java
/// interface `top` of the class files the universe reads: a trait constructor of its own, as a
/// Scala trait has, in place of the reader's `<init>()`, and its abstract methods; the interface
/// without the class file's `ABSTRACT`, which a Scala trait lacks. `None` for a name not defined
/// by Java, as a Scala 2 class. Refused: a Java class, a generic interface, a constructor with
/// parameters (an annotation's), a default or static method, a field, a generic method.
pub fn interface_tree(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    top: &str,
) -> Result<Option<TNodeId>, String> {
    let class_ref = u.class_ref(top);
    let Some(class) = u.class_symbol(class_ref).filter(|&c| u.is_java_defined(c)) else { return Ok(None) };
    if !u.is_trait(class) {
        return Err("a Java class with code".into());
    }
    if !u.type_params(class).is_empty() {
        return Err("a generic Java interface".into());
    }
    let flags = u.symbol(class).flags.without(tasty::tags::ABSTRACT);
    u.set_flags(class, flags);

    let mut body = Vec::new();
    for member in u.decls(class).map_err(|e| format!("{e:?}"))? {
        let sym = u.symbol(member);
        if sym.name == nme::CONSTRUCTOR {
            let info = u.info(member);
            if u.method(info).is_some_and(|m| m.params.is_empty()) {
                continue;
            }
            return Err(format!("a Java constructor with parameters ({})", u.full_name(member)));
        }
        if sym.kind != Kind::Def || sym.flags.has(tasty::tags::STATIC) || !u.is_deferred(member) {
            return Err(format!("a Java member with code ({})", u.full_name(member)));
        }
        body.push(abstract_def(u, tpd, names, member)?);
    }

    let constr = trait_constructor(u, class);
    let constr = abstract_def(u, tpd, names, constr)?;
    let parents: Vec<TNodeId> = u.parents(class).into_iter().map(|p| type_tree(tpd, p)).collect();
    let (parents, body) = (tpd.list(&parents), tpd.list(&body));
    let template = T::Template { constr, parents, self_: None, body };
    let template = tpd.node(template, Span::NONE, None, Some(class));
    let name = TName { name: names.intern(&u.symbol(class).name), is_type: true };
    let def = tpd.node(T::TypeDef { name, rhs: template }, Span::NONE, Some(class_ref), Some(class));

    let package = u.symbol(class).owner.ok_or("a class without a package")?;
    let unit = u.defn().unit;
    let pid = Build::new(tpd, u, names, unit).static_ident(package, Span::NONE);
    let stats = tpd.list(&[def]);
    Ok(Some(tpd.node(T::PackageDef { pid, stats }, Span::NONE, None, Some(package))))
}

/// The constructor `<init>(): Unit` a Scala trait has, entered into `class`.
fn trait_constructor(u: &mut Universe, class: SymbolId) -> SymbolId {
    let constructor = u.define(symbol(nme::CONSTRUCTOR, Kind::Def, class, Flags::default()));
    let unit = u.class_ref(tasty::defn::UNIT);
    let binder = u.fresh_binder();
    let info = u.intern_method(binder, &[], unit, false, false);
    u.set_info(constructor, info);
    u.set_deferred(constructor, true);
    constructor
}

/// The definition without a body of method `method`, its parameters entered as its symbols.
fn abstract_def(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    method: SymbolId,
) -> Result<TNodeId, String> {
    let info = u.info(method);
    let Some(m) = u.method(info) else {
        return Err(format!("a generic Java method ({})", u.full_name(method)));
    };
    let (params, result) = (m.params.to_vec(), m.result);
    if u.method(result).is_some() {
        return Err(format!("a Java method of several clauses ({})", u.full_name(method)));
    }

    let mut defs = Vec::with_capacity(params.len());
    for (name, tpe) in params {
        let name = u.name(name).to_owned();
        let param = u.define(symbol(&name, Kind::Param, method, Flags::default()));
        u.set_info(param, tpe);
        let tpt = type_tree(tpd, tpe);
        let tname = TName { name: names.intern(&name), is_type: false };
        defs.push(tpd.node(T::ValDef { name: tname, tpt, rhs: None }, Span::NONE, Some(tpe), Some(param)));
    }
    let tpt = type_tree(tpd, result);
    let unit = u.defn().unit;
    Ok(Build::new(tpd, u, names, unit).def_def(method, &[&defs], tpt, None, Span::NONE))
}

/// A type tree of type `tpe`.
fn type_tree(tpd: &mut Tpd, tpe: tasty::TypeId) -> TNodeId {
    tpd.node(T::TypeTree { inferred: false }, Span::NONE, Some(tpe), None)
}
