// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The top-level exports of classes and objects (dotty's `genTopLevelExports`,
//! `topLevelExportsOf`).

use super::hash_order::{case_class_hash, hash_map_order, string_hash};
use super::js_exports::Members;
use super::{Gen, unsupported};
use lower::{DEFAULT_MODULE_ID, JS_EXPORT_TOP_LEVEL, Result, annotations_of};
use names::name_kinds::SETTER_SUFFIX;
use sjsir::{TopLevelExportDef, TopLevelExportKind};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
use typer::tpd::TNodeId;

/// The name of dotty's class of a top-level export, whose hash orders them.
const TOP_LEVEL_EXPORT_INFO: &str = "TopLevelExportInfo";

impl Gen<'_, '_> {
    /// Generates the top-level exports of class `class` and of its members `members` (dotty's
    /// `genTopLevelExports`): an object, a non-native JS class of definition `td`, the
    /// constructors of a Scala class and the methods of an object as static JS methods, the
    /// fields of an object, in the order of dotty's hash map of them. Refuses a field and a method
    /// exported under one name.
    pub fn gen_top_level_exports(
        &mut self,
        (class, td): (SymbolId, TNodeId),
        members: &Members,
    ) -> Result<Vec<TopLevelExportDef>> {
        let mut groups: Vec<((String, String), Span, Members)> = Vec::new();
        for (sym, def) in std::iter::once((class, td)).chain(members.iter().copied()) {
            for (key, at) in self.top_level_exports_of(class, sym) {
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
            let export_name = js_name.as_str().into();
            let kind = if self.l.u.is_static_module(first) {
                TopLevelExportKind::Module { export_name }
            } else if self.l.u.is_class(first) {
                TopLevelExportKind::JsClass { export_name }
            } else if self.l.u.symbol(first).kind != Kind::Def {
                let pos = self.pos(at);
                let field = self.backing_field(first).unwrap_or(first);
                TopLevelExportKind::Field { export_name, field: self.field_ident(field, &pos)? }
            } else {
                if alts.iter().any(|&(s, _)| self.l.u.symbol(s).kind != Kind::Def) {
                    let message = "a @JSExportTopLevel of a field and a method of one name on Scala.js";
                    return unsupported(at, message);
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
    fn top_level_exports_of(&mut self, class: SymbolId, sym: SymbolId) -> Vec<((String, String), Span)> {
        let scala_class = |g: &mut Self, c: SymbolId| {
            g.l.u.is_class(c) && !g.l.u.is_module_class(c) && !g.l.u.is_trait(c) && !g.is_js_type(c)
        };
        if scala_class(self, sym) || self.l.u.is_module(sym) || self.is_accessor(sym) {
            return Vec::new();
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
        out
    }

    /// Tells whether method `m` is the getter or setter of a field.
    pub fn is_accessor(&mut self, m: SymbolId) -> bool {
        if self.l.u.symbol(m).kind != Kind::Def {
            return false;
        }
        let owner = self.l.u.symbol(m).owner.expect("a member's class");
        let getter_name = self.l.u.symbol(m).name.strip_suffix(SETTER_SUFFIX).map(str::to_owned);
        let decls = self.l.u.symbol(owner).decls.clone();
        let mut getters = decls.into_iter().filter_map(|f| self.l.field_getter(f));
        getters.any(|g| g == m || getter_name.as_deref().is_some_and(|n| self.l.u.symbol(g).name == n))
    }
}
