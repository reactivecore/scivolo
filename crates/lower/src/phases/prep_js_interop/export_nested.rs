// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSExports.scala
//! The exporters of the classes and objects of a class (dotty's `genExportDefs` of a
//! constructor, an object and a JS class).

use super::constructor_of::js_constructor_of;
use super::export_infos::{Destination, exports_of};
use super::export_proxies::{ProxyTarget, default_params, proxy_def, result_to_any};
use super::exporters::{METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX};
use super::is_js_type;
use crate::definitions::{symbol, type_ref};
use crate::{Lower, Result, unsupported};
use tasty::tags::{FINAL, PROTECTED, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Generates the exporters class `owner` gets of its class or object of definition `td`, in
/// dotty's order (dotty's `genExport` of a class, an object and their constructors): an object
/// as a property returning it, a JS class as one returning its constructor, the exported
/// constructors of a Scala class as methods creating an instance. Refuses an exported constructor
/// with default arguments.
pub fn nested_exporters(l: &mut Lower, owner: SymbolId, td: TNodeId) -> Result<Vec<TNodeId>> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let mut out = Vec::new();
    if l.u.is_module_class(class) || l.u.is_trait(class) || is_js_type(l, class) {
        for info in exports_of(l, class, l.tpd.span(td), false) {
            if info.destination != Destination::Normal || l.u.is_trait(class) {
                continue;
            }
            let value = match l.u.is_module_class(class) {
                true => {
                    let module = l.u.source_module(class).expect("an object's value");
                    let this = l.this(owner, info.span);
                    l.select(this, module, info.span)
                }
                false => {
                    let tpe = type_ref(l.u, class);
                    js_constructor_of(l, tpe)
                }
            };
            let any = type_ref(l.u, l.u.defn().any);
            let exporter = exporter(l, (owner, class), (PROP_EXPORT_PREFIX, &info.js_name), any);
            out.push(proxy_def(l, (owner, ProxyTarget::Value(value)), exporter, info.span)?);
        }
        return Ok(out);
    }

    let template = l.tpd.class_template(td).expect("a class template");
    let ctors = std::iter::once(template.constr).chain(l.tpd.items(template.body).iter().copied());
    let ctors: Vec<TNodeId> = ctors.filter(|&d| matches!(l.tpd.tree(d), Tree::DefDef { .. })).collect();
    for def in ctors {
        let Some(ctor) = l.tpd.sym(def).filter(|&c| l.u.is_constructor(c)) else { continue };
        for info in exports_of(l, ctor, l.tpd.span(def), def == template.constr) {
            if info.destination != Destination::Normal {
                continue;
            }
            if default_params(l, ctor).contains(&true) {
                return unsupported(
                    info.span,
                    "a @JSExport of a constructor with default arguments on Scala.js",
                );
            }
            let created = type_ref(l.u, class);
            let ctor_info = l.u.info(ctor);
            let info_tpe = result_to_any(l, ctor_info, created);
            let exporter = exporter(l, (owner, class), (METHOD_EXPORT_PREFIX, &info.js_name), info_tpe);
            out.push(proxy_def(l, (owner, ProxyTarget::Constructor(ctor)), exporter, info.span)?);
        }
    }
    Ok(out)
}

/// Defines exporter `prefix` + `js_name` of type `info` in `owner` for class `class`, of its
/// protected and final flags, final for an object's class.
fn exporter(
    l: &mut Lower,
    (owner, class): (SymbolId, SymbolId),
    (prefix, js_name): (&str, &str),
    info: tasty::TypeId,
) -> SymbolId {
    let flags = l.u.symbol(class).flags;
    let mut copied = Flags::default().with(SYNTHETIC);
    for flag in [PROTECTED, FINAL] {
        if flags.has(flag) || flag == FINAL && l.u.is_module_class(class) {
            copied = copied.with(flag);
        }
    }
    let exporter = l.u.define(symbol(&format!("{prefix}{js_name}"), Kind::Def, owner, copied));
    l.u.set_info(exporter, info);
    exporter
}
