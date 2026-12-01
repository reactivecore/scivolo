// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkOverride` error on an exporter that overrides the exporter of a base class.

use super::export_infos::{JS_EXPORT, JS_EXPORT_ALL, default_js_name, is_js_property, is_public};
use super::export_proxies::result_to_any;
use super::exporters::{METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX};
use super::load_spec_args::annotations_of;
use crate::Lower;
use crate::definitions::type_ref;
use syntax::ast::Span;
use syntax::diag::{Message, MessageId};
use tasty::tags::SYNTHETIC;
use tasty::{Kind, SymbolId};

/// dotty's error id of an override error (`OverrideErrorID`).
const OVERRIDE_ERROR: u16 = 164;

/// An exporter about to be added: its name, the member it calls and the class it goes into.
pub struct NewExporter<'a> {
    pub name: &'a str,
    pub target: SymbolId,
    pub class: SymbolId,
}

/// Reports at `at` dotty's "needs `override` modifier" error (E164) of `RefChecks` if exporter
/// `exp` overrides the exporter of a base class: `@JSExport override def m(x: Int)` in
/// `B extends A` where `A` exports `m(x: Int)` under the same JS name, also through
/// `@JSExportAll`. A base class of this run has no exporters yet, its members' exports count; one
/// read from TASTy has its exporters there.
pub fn check_overrides(l: &mut Lower, exp: &NewExporter<'_>, at: Span) {
    let site = l.u.this_type(exp.class);
    let mut bases = l.u.linearization(exp.class);
    bases.retain(|&b| b != exp.class);
    for base in bases {
        let from_tasty = l.u.symbol(base).tree.is_some();
        let decls = l.u.symbol(base).decls.clone();
        for d in decls {
            let exports = match from_tasty {
                true => l.u.symbol(d).name == exp.name,
                false => exporter_names(l, d).iter().any(|n| n == exp.name),
            };
            if !exports {
                continue;
            }
            let method = exp.name.starts_with(METHOD_EXPORT_PREFIX);
            if method && !l.u.info_matches(site, exp.target, d) {
                continue;
            }
            let (other, mine) = match method {
                true => (shown_info(l, site, d), shown_info(l, site, exp.target)),
                false => ("=> Any".to_owned(), "=> Any".to_owned()),
            };
            let kind = if l.u.is_trait(base) { "trait" } else { "class" };
            let text = format!(
                "error overriding method {} in {kind} {} of type {other};\n  method {} of type {mine} needs `override` modifier",
                exp.name,
                l.u.symbol(base).name,
                exp.name,
            );
            let id = MessageId { code: OVERRIDE_ERROR, kind: "Declaration", explained: false };
            l.report_error(at, Message { text, id: Some(id) });
            return;
        }
    }
}

/// Lists the names of the exporters of member `d` of a Scala class: one per `@JSExport`, and one
/// if its class is `@JSExportAll` and `d` public.
fn exporter_names(l: &mut Lower, d: SymbolId) -> Vec<String> {
    if !l.u.symbol(d).kind.is_term() || l.u.is_constructor(d) || l.u.is_module(d) {
        return Vec::new();
    }
    let owner = l.u.symbol(d).owner.expect("a member's class");
    let mut names: Vec<String> = annotations_of(l, d, &[JS_EXPORT])
        .into_iter()
        .map(|(_, a)| a.string(0).map_or_else(|| default_js_name(l, d), str::to_owned))
        .collect();
    let all = !annotations_of(l, owner, &[JS_EXPORT_ALL]).is_empty();
    if all && is_public(l, d) && !l.u.symbol(d).flags.has(SYNTHETIC) {
        names.push(default_js_name(l, d));
    }
    let prefix = match l.u.symbol(d).kind != Kind::Def || is_js_property(l, d) {
        true => PROP_EXPORT_PREFIX,
        false => METHOD_EXPORT_PREFIX,
    };
    names.into_iter().map(|n| format!("{prefix}{n}")).collect()
}

/// Shows the type of the exporter of method `m` as a member of `site`: `m`'s, its result `Any`.
fn shown_info(l: &mut Lower, site: tasty::TypeId, m: SymbolId) -> String {
    let info = l.u.member_info(site, m);
    let any = type_ref(l.u, l.u.defn().any);
    let exporter = result_to_any(l, info, any);
    l.u.show_user(exporter)
}
