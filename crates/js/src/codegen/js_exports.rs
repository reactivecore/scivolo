// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The JS members and top-level exports of Scala classes and objects (dotty's
//! `genMemberExports`, `genMemberExport`, `genTopLevelExports`).

use super::hash_order::{case_class_hash, hash_map_order, string_hash};
use super::{Gen, unsupported};
use lower::{
    DEFAULT_MODULE_ID, JS_EXPORT_TOP_LEVEL, METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX, Result, annotations_of,
};
use names::name_kinds::DEFAULT_GETTER;
use sjsir::{JsMethodPropDef, TopLevelExportDef, TopLevelExportKind};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// The name of dotty's class of a top-level export, whose hash orders them.
const TOP_LEVEL_EXPORT_INFO: &str = "TopLevelExportInfo";

/// The members of a class definition, each with its definition.
type Members = Vec<(SymbolId, TNodeId)>;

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

    /// Generates the top-level exports of class `class` and of its members `members` (dotty's
    /// `genTopLevelExports`): an object, a non-native JS class of definition `td`, the
    /// constructors of a Scala class and the methods of an object as static JS methods, in the
    /// order of dotty's hash map of them. Refuses exported fields.
    pub fn gen_top_level_exports(
        &mut self,
        (class, td): (SymbolId, TNodeId),
        members: &Members,
    ) -> Result<Vec<TopLevelExportDef>> {
        let mut groups: Vec<((String, String), Span, Members)> = Vec::new();
        for (sym, def) in std::iter::once((class, td)).chain(members.iter().copied()) {
            for (key, at) in self.top_level_exports_of(class, sym)? {
                match groups.iter_mut().find(|(k, ..)| *k == key) {
                    Some((.., alts)) => alts.push((sym, def)),
                    None => groups.push((key, at, vec![(sym, def)])),
                }
            }
        }
        let keyed = groups.into_iter().map(|g| {
            let fields = [string_hash(&g.0.0), string_hash(&g.0.1)];
            (case_class_hash(TOP_LEVEL_EXPORT_INFO, &fields), g)
        });

        let mut out = Vec::new();
        for ((module_id, js_name), at, alts) in hash_map_order(keyed.collect()) {
            let first = alts[0].0;
            let kind = if self.l.u.is_static_module(first) {
                TopLevelExportKind::Module { export_name: js_name.as_str().into() }
            } else if self.l.u.is_class(first) {
                TopLevelExportKind::JsClass { export_name: js_name.as_str().into() }
            } else {
                if alts.iter().any(|&(s, _)| self.l.u.symbol(s).kind != Kind::Def) {
                    return unsupported(at, "a @JSExportTopLevel of a field on Scala.js");
                }
                let outer = std::mem::take(&mut self.locals);
                let method = self.gen_export_method(&js_name, &alts, true);
                self.locals = outer;
                TopLevelExportKind::Method(Box::new(method?))
            };
            let module_id = module_id.as_str().into();
            out.push(TopLevelExportDef { module_id, kind, pos: self.pos(at) });
        }
        Ok(out)
    }

    /// Lists the top-level exports of `sym`, `class` or one of its members, each as its module ID
    /// and JS name with the span of its annotation (dotty's `topLevelExportsOf`): none of a Scala
    /// class, which its constructors export, nor of an accessor.
    fn top_level_exports_of(
        &mut self,
        class: SymbolId,
        sym: SymbolId,
    ) -> Result<Vec<((String, String), Span)>> {
        let scala_class = |g: &mut Self, c: SymbolId| {
            g.l.u.is_class(c) && !g.l.u.is_module_class(c) && !g.l.u.is_trait(c) && !g.is_js_type(c)
        };
        if scala_class(self, sym) || self.l.u.is_module(sym) || self.is_accessor(sym) {
            return Ok(Vec::new());
        }
        let annotated = match self.l.u.is_constructor(sym) && scala_class(self, class) {
            true => class,
            false => sym,
        };
        let mut out = Vec::new();
        for (_, annot) in annotations_of(self.l, annotated, &[JS_EXPORT_TOP_LEVEL]) {
            let Some(js_name) = annot.string(0) else { continue };
            let module_id = annot.string(1).unwrap_or(DEFAULT_MODULE_ID);
            out.push(((module_id.to_owned(), js_name.to_owned()), annot.span));
        }
        Ok(out)
    }

    /// Tells whether method `m` is the getter or setter of a field.
    fn is_accessor(&mut self, m: SymbolId) -> bool {
        if self.l.u.symbol(m).kind != Kind::Def {
            return false;
        }
        let owner = self.l.u.symbol(m).owner.expect("a member's class");
        let decls = self.l.u.symbol(owner).decls.clone();
        decls.into_iter().any(|f| self.l.field_getter(f) == Some(m))
    }
}
