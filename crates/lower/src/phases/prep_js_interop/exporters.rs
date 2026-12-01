// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSExports.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSExportUtils.scala
//! The exporters of the members of Scala classes and objects that JS sees under their exported
//! names (dotty's `genExport`, `genExportDefs`, `genExportDefaultGetter`).

use super::export_clashes::{Exporter, report_clash};
use super::export_destinations::check_static_fields_first;
use super::export_infos::{Destination, ExportInfo, exports_of, is_js_property};
use super::export_nested::nested_exporters;
use super::export_overrides::{NewExporter, check_overrides};
use super::export_proxies::{ProxyTarget, default_params, proxy_def, result_to_any};
use super::is_js_type;
use crate::definitions::{symbol, type_ref};
use crate::{Lower, Result};
use names::name_kinds::DEFAULT_GETTER;
use syntax::diag::{Diagnostic, Diagnostics, Level};
use tasty::tags::{FINAL, PROTECTED, SYNTHETIC};
use tasty::{Erased, Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// The prefix of the names of exporters of methods (dotty's `MethodExportPrefix`).
pub const METHOD_EXPORT_PREFIX: &str = "$js$exported$meth$";
/// The prefix of the names of exporters of properties (dotty's `PropExportPrefix`).
pub const PROP_EXPORT_PREFIX: &str = "$js$exported$prop$";

/// Adds to each class and object of unit `root` the exporters of its members (dotty's
/// `genExport` of `transformMemberDef` and `transformTemplate`) and of its classes and objects
/// (`nested_exporters`), after its other members; reports dotty's errors on all exports, also
/// of local vals and defs. Runs before the unit is pickled, as dotty's `PrepJSInterop` runs before
/// `Pickler`, which pickles the exporters. Refuses what `nested_exporters` refuses, after
/// reporting the errors of all classes.
pub fn add(l: &mut Lower, root: TNodeId) -> Result<()> {
    let (classes, locals) = l.tpd.fold((Vec::new(), Vec::new()), root, &mut |mut out, t| {
        match l.tpd.tree(t) {
            Tree::TypeDef { .. } if l.tpd.class_template(t).is_some() => out.0.push(t),
            Tree::ValDef { .. } | Tree::DefDef { .. } => out.1.push(t),
            _ => {}
        }
        out
    });
    for t in locals {
        let Some(s) = l.tpd.sym(t) else { continue };
        if l.u.in_method_or_value(s) && !l.u.is_module(s) && l.u.symbol(s).kind != Kind::Param {
            let at = l.tpd.span(t);
            exports_of(l, s, at, false);
        }
    }
    let mut refused = Ok(());
    for td in classes {
        refused = refused.and(add_to_class(l, td));
    }
    refused
}

/// Reports `diags`, the diagnostics `add` gave before pickling, after the other errors of the unit,
/// an error overlapping one of those dropped as `Lower::report_error` drops it.
pub fn report_diags(l: &mut Lower, diags: Diagnostics) {
    for d in diags.items {
        let overlaps = |e: &Diagnostic| {
            e.level == Level::Error && e.offset.is_some() && e.start <= d.end && d.start <= e.end
        };
        let shadowed = d.level == Level::Error && d.offset.is_some() && l.warnings.items.iter().any(overlaps);
        if !shadowed {
            l.warnings.items.push(d);
        }
    }
}

/// Adds the exporters of the members of class definition `td`, after checking the exports of
/// the class itself.
fn add_to_class(l: &mut Lower, td: TNodeId) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let scala_class = !l.u.is_module_class(class) && !l.u.is_trait(class) && !is_js_type(l, class);
    let nested = l.u.symbol(class).owner.is_some_and(|o| l.u.is_class(o));
    let mut refused = Ok(());
    if !scala_class && !nested {
        exports_of(l, class, l.tpd.span(td), false);
    }

    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { return Ok(()) };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return Ok(()) };
    let stats = l.tpd.items(body).to_vec();
    if l.u.is_module_class(class) {
        check_static_fields_first(l, &stats);
    }
    let mut exporters = Vec::new();
    let mut signatures: Vec<((String, Vec<Erased>), Exporter)> = Vec::new();
    let mut clashes = Vec::new();
    for stat in std::iter::once(constr).chain(stats.iter().copied()) {
        if matches!(l.tpd.tree(stat), Tree::TypeDef { .. }) && l.tpd.class_template(stat).is_some() {
            match nested_exporters(l, class, stat) {
                Ok(defs) => exporters.extend(defs),
                Err(e) => refused = refused.and(Err(e)),
            }
            continue;
        }
        if !matches!(l.tpd.tree(stat), Tree::DefDef { .. } | Tree::ValDef { .. }) {
            continue;
        }
        let Some(sym) = l.tpd.sym(stat).filter(|&s| !l.u.is_module(s)) else { continue };
        let at = l.tpd.span(stat);
        let ctor = l.u.is_constructor(sym);
        if ctor && (l.u.is_module_class(class) || nested) {
            continue;
        }
        let primary = stat == constr && scala_class;
        for info in exports_of(l, sym, at, primary) {
            if info.destination == Destination::Normal && !ctor {
                let defs = export_defs(l, class, sym, &info)?;
                let exporter = l.tpd.sym(defs[0]).expect("an exporter's symbol");
                let signature = (l.u.symbol(exporter).name.clone(), erased_params(l, sym));
                let this = Exporter { sym: exporter, span: info.span };
                for (_, earlier) in signatures.iter().rev().filter(|(s, _)| *s == signature) {
                    if !clashes.contains(&earlier.span) {
                        clashes.push(earlier.span);
                        report_clash(l, earlier, &this);
                    }
                }
                signatures.push((signature, this));
                exporters.extend(defs);
            }
        }
    }
    if !exporters.is_empty() {
        let body = l.tpd.list(&[stats, exporters].concat());
        l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    }
    refused
}

/// Erases the parameter types of member `sym`, none for a value.
fn erased_params(l: &mut Lower, sym: SymbolId) -> Vec<Erased> {
    match l.u.symbol(sym).kind {
        Kind::Def => l.u.erased_method(sym).0,
        _ => Vec::new(),
    }
}

/// Generates the exporter of member `sym` of `class` for export `info`, then those of its default
/// getters (dotty's `genExportDefs`): a method of the exported name calling `sym`, its result
/// typed `Any`, at the annotation.
fn export_defs(l: &mut Lower, class: SymbolId, sym: SymbolId, info: &ExportInfo) -> Result<Vec<TNodeId>> {
    let method = l.u.symbol(sym).kind == Kind::Def;
    let prop = !method || is_js_property(l, sym);
    let prefix = if prop { PROP_EXPORT_PREFIX } else { METHOD_EXPORT_PREFIX };
    let name = format!("{prefix}{}", info.js_name);
    let flags = l.u.symbol(sym).flags;
    let mut copied = Flags::default().with(SYNTHETIC);
    for flag in [PROTECTED, FINAL] {
        if flags.has(flag) {
            copied = copied.with(flag);
        }
    }
    let any = type_ref(l.u, l.u.defn().any);
    let exp_info = match method {
        true => {
            let info = l.u.info(sym);
            result_to_any(l, info, any)
        }
        false => any,
    };
    check_overrides(l, &NewExporter { name: &name, target: sym, class }, info.span);
    let exporter = l.u.define(symbol(&name, Kind::Def, class, copied));
    l.u.set_info(exporter, exp_info);
    l.coords.insert(exporter, info.span);
    let mut out = vec![proxy_def(l, (class, ProxyTarget::Member(sym)), exporter, info.span)?];

    let target_name = l.u.symbol(sym).name.clone();
    let defaults = default_params(l, sym);
    for (i, _) in defaults.iter().enumerate().filter(|(_, d)| **d) {
        let getters = l.u.decls_named(class, format!("{target_name}{DEFAULT_GETTER}{}", i + 1).as_str());
        let [getter] = getters[..] else { continue };
        let name = format!("{name}{DEFAULT_GETTER}{}", i + 1);
        let flags = l.u.symbol(getter).flags;
        let exp_getter = l.u.define(symbol(&name, Kind::Def, class, flags));
        let getter_info = l.u.info(getter);
        l.u.set_info(exp_getter, getter_info);
        l.coords.insert(exp_getter, info.span);
        out.push(proxy_def(l, (class, ProxyTarget::Member(getter)), exp_getter, info.span)?);
    }
    Ok(out)
}
