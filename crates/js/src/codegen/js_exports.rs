// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The JS members of Scala classes and objects their exporters give (dotty's
//! `genMemberExports`, `genMemberExport`).

use super::Gen;
use super::js_names::JsName;
use lower::{METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX, Result};
use sjsir::{JsMethodPropDef, TopLevelExportDef};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// The members of a class definition, each with its definition.
pub type Members = Vec<(SymbolId, TNodeId)>;

impl Gen<'_, '_> {
    /// Generates the JS members and the top-level exports of Scala class or object `class` of
    /// definition `td`.
    pub fn gen_exports(
        &mut self,
        (class, td): (SymbolId, TNodeId),
    ) -> Result<(Vec<JsMethodPropDef>, Vec<TopLevelExportDef>)> {
        let template = self.l.tpd.class_template(td).expect("a class template");
        let stats = std::iter::once(template.constr).chain(self.l.tpd.items(template.body).iter().copied());
        let defs = stats.filter(|&t| matches!(self.l.tpd.tree(t), Tree::DefDef { .. } | Tree::ValDef { .. }));
        let members: Members = defs.filter_map(|t| self.l.tpd.sym(t).map(|s| (s, t))).collect();
        Ok((self.gen_member_exports(class, &members)?, self.gen_top_level_exports((class, td), &members)?))
    }

    /// Generates the JS methods and properties of the exporters Scala class `class` of members
    /// `members` declares or inherits, one per exported name its superclass does not export with
    /// the same signature (dotty's `genMemberExports`): its own names in their order, then the
    /// inherited ones; their alternatives as `class_exporters` gives them.
    fn gen_member_exports(&mut self, class: SymbolId, members: &Members) -> Result<Vec<JsMethodPropDef>> {
        let exporters = self.class_exporters(class, members)?;
        let own = exporters.iter().rev().filter(|e| members.contains(e));
        let inherited = exporters.iter().filter(|e| !members.contains(e));
        let mut names: Vec<String> = Vec::new();
        for &(m, _) in own.chain(inherited) {
            let name = self.l.u.symbol(m).name.clone();
            if !names.contains(&name) && !self.exported_by_superclass(class, m) {
                names.push(name);
            }
        }

        let mut out = Vec::new();
        for name in names {
            let alts: Members =
                exporters.iter().copied().filter(|&(m, _)| self.l.u.symbol(m).name == name).collect();
            let (js_name, prop) = match name.strip_prefix(PROP_EXPORT_PREFIX) {
                Some(js) => (js.to_owned(), true),
                None => (name.strip_prefix(METHOD_EXPORT_PREFIX).unwrap_or(&name).to_owned(), false),
            };
            self.check_export_kind_conflict(class, (&js_name, prop), &alts);
            let outer = std::mem::take(&mut self.locals);
            let js_name = JsName::Literal(js_name);
            let def = match prop {
                true => self.gen_export_property(&js_name, &alts, false).map(JsMethodPropDef::Property),
                false => self.gen_export_method(&js_name, &alts, false).map(JsMethodPropDef::Method),
            };
            self.locals = outer;
            out.push(def?);
        }
        Ok(out)
    }

    /// Reports an exported method and property of one JS name `js_name` (dotty's
    /// `genMemberExport`), `prop` for alternatives `alts` exporting a property.
    fn check_export_kind_conflict(&mut self, class: SymbolId, (js_name, prop): (&str, bool), alts: &Members) {
        let other = format!("{}{js_name}", if prop { METHOD_EXPORT_PREFIX } else { PROP_EXPORT_PREFIX });
        let bases = self.l.u.linearization(class);
        let conflicting =
            bases.into_iter().find_map(|b| self.l.u.decls_named(b, other.as_str()).first().copied());
        let Some(conflicting) = conflicting else { return };
        let kind = if prop { "property" } else { "method" };
        let full = self.l.u.full_name(conflicting);
        let own = alts.iter().filter(|&&(m, _)| self.l.u.symbol(m).owner == Some(class));
        let at = own.map(|&(_, t)| self.l.tpd.span(t)).min_by_key(|s| s.point());
        let at =
            at.or_else(|| self.unit_classes.get(&class).map(|&td| self.l.tpd.span(td))).unwrap_or(Span::NONE);
        self.l.report_error(at, format!("Exported {kind} {js_name} conflicts with {full}"));
    }
}
