// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala

use super::js_dispatch::{ARG, Exported, Registry, any_param};
use super::js_export_calls::namespace;
use super::js_names::JsName;
use super::{Gen, ir};
use lower::Result;
use sjsir::{JsPropertyDef, LocalName, MemberFlags, Version};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::TNodeId;

impl Gen<'_, '_> {
    /// Generates JS property `name` of the getter and the setters among `alts`, a static one if
    /// `static_` (dotty's `genExportProperty`): the setters dispatched by the type of their
    /// argument; the property and its setter's parameter at the bare span of the first, its name
    /// at its position. More than one getter is dotty's error.
    pub fn gen_export_property(
        &mut self,
        name: &JsName,
        alts: &[(SymbolId, TNodeId)],
        static_: bool,
    ) -> Result<JsPropertyDef> {
        let pos = self.bare_span_pos(alts[0].1);
        let name_pos = self.pos_of(alts[0].1);
        let (getters, setters): (Vec<_>, Vec<_>) =
            alts.iter().copied().partition(|&(m, _)| self.l.u.erased_method(m).0.is_empty());
        let display = self.display_js_name(name);
        if getters.len() > 1 {
            let all: Vec<(SymbolId, Span)> = alts.iter().map(|&(m, t)| (m, self.l.tpd.span(t))).collect();
            self.report_cannot_disambiguate(&display, &all);
        }

        let getter_body = match getters.first() {
            Some(&(m, dd)) => {
                let mut exported = Exported::of(self, m)?;
                exported.static_ = static_;
                let registry = Registry { fixed: Vec::new(), rest: None };
                let at = self.pos_of(dd);
                Some(self.gen_apply_for_exported(&exported, &registry, &at)?)
            }
            None => None,
        };

        let setter_arg_and_body = match setters.is_empty() {
            true => None,
            false => {
                let arg = ir(LocalName::new(self.locals.fresh(Some(ARG))))?;
                let param = any_param(&arg, &pos);
                let registry = Registry { fixed: vec![arg], rest: None };
                let overloads = self.overloads_of(&setters, static_)?;
                let group: Vec<usize> = (0..overloads.len()).collect();
                let outer = self.dispatch_name.replace(display);
                let body = self.dispatch_same_argc(&overloads, &group, &registry, (0, None));
                self.dispatch_name = outer;
                Some((param, body?))
            }
        };
        Ok(JsPropertyDef {
            flags: MemberFlags::default().with_namespace(namespace(static_)),
            name: self.js_name_tree(name, &name_pos)?,
            getter_body,
            setter_arg_and_body,
            version: Version::Unversioned,
            pos,
        })
    }
}
