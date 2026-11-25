// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The JS members of Scala classes and objects their exporters give (dotty's
//! `genMemberExports`, `genMemberExport`).

use super::{Gen, unsupported};
use lower::{METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX, Result};
use names::name_kinds::DEFAULT_GETTER;
use sjsir::{JsMethodPropDef, TopLevelExportDef};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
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

    /// Generates the JS methods and properties of the exporters among `members` of Scala class
    /// `class`, one per exported name in their order (dotty's `genMemberExports`): their
    /// alternatives the last defined first. Refuses exports also inherited from a base class or
    /// trait.
    fn gen_member_exports(&mut self, class: SymbolId, members: &Members) -> Result<Vec<JsMethodPropDef>> {
        let exporters: Members = members.iter().copied().filter(|&(m, _)| self.is_exporter(m)).collect();
        let mut names: Vec<String> = Vec::new();
        for &(m, _) in &exporters {
            let name = &self.l.u.symbol(m).name;
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        self.check_no_inherited_exports(class, &names, exporters.first().map(|e| e.1))?;

        let mut out = Vec::new();
        for name in names {
            let alts: Members =
                exporters.iter().rev().copied().filter(|&(m, _)| self.l.u.symbol(m).name == name).collect();
            let (js_name, prop) = match name.strip_prefix(PROP_EXPORT_PREFIX) {
                Some(js) => (js.to_owned(), true),
                None => (name.strip_prefix(METHOD_EXPORT_PREFIX).unwrap_or(&name).to_owned(), false),
            };
            self.check_export_kind_conflict(class, (&js_name, prop), &alts);
            let outer = std::mem::take(&mut self.locals);
            let def = match prop {
                true => self.gen_export_property(&js_name, &alts, false).map(JsMethodPropDef::Property),
                false => self.gen_export_method(&js_name, &alts, false).map(JsMethodPropDef::Method),
            };
            self.locals = outer;
            out.push(def?);
        }
        Ok(out)
    }

    /// Tells whether method `m` is an exporter (dotty's `isExportName`).
    fn is_exporter(&self, m: SymbolId) -> bool {
        let name = &self.l.u.symbol(m).name;
        self.l.u.symbol(m).kind == Kind::Def
            && (name.starts_with(METHOD_EXPORT_PREFIX) || name.starts_with(PROP_EXPORT_PREFIX))
            && !name.contains(DEFAULT_GETTER)
    }

    /// Refuses exporters of `class` named among `names` or by a trait it extends that its base
    /// classes also declare.
    fn check_no_inherited_exports(
        &mut self,
        class: SymbolId,
        names: &[String],
        first: Option<TNodeId>,
    ) -> Result<()> {
        let at = first.map_or(Span::NONE, |t| self.l.tpd.span(t));
        for base in self.l.u.linearization(class).into_iter().skip(1) {
            for d in self.l.u.symbol(base).decls.clone() {
                if !self.is_exporter(d) {
                    continue;
                }
                let redeclared = names.contains(&self.l.u.symbol(d).name);
                if redeclared || self.l.u.is_trait(base) && !self.l.u.is_trait(class) {
                    return unsupported(
                        at,
                        "a JS export also inherited from a base class or trait on Scala.js",
                    );
                }
            }
        }
        Ok(())
    }

    /// Reports an exported method and property of one JS name `js_name` (dotty's
    /// `genMemberExport`), `prop` for alternatives `alts` exporting a property.
    fn check_export_kind_conflict(&mut self, class: SymbolId, (js_name, prop): (&str, bool), alts: &Members) {
        let other = format!("{}{js_name}", if prop { METHOD_EXPORT_PREFIX } else { PROP_EXPORT_PREFIX });
        let Some(conflicting) = self.l.u.decls_named(class, other.as_str()).first().copied() else { return };
        let kind = if prop { "property" } else { "method" };
        let full = self.l.u.full_name(conflicting);
        let at =
            alts.iter().map(|&(_, t)| self.l.tpd.span(t)).min_by_key(|s| s.point()).unwrap_or(Span::NONE);
        self.l.report_error(at, format!("Exported {kind} {js_name} conflicts with {full}"));
    }
}
