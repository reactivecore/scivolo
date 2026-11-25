// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The JS methods and properties of a non-native JS class calling its exposed methods (dotty's
//! `genJSClassDispatchers`, `genExportMethod`, `genExportProperty`).

use super::js_dispatch::{ARG, Exported, Registry, any_param};
use super::js_export_calls::namespace;
use super::js_overloads::Overload;
use super::js_types::Convention;
use super::{Gen, ir, unsupported};
use lower::Result;
use names::nme;
use sjsir::{
    JsMethodDef, JsMethodPropDef, JsPropertyDef, LocalName, MemberFlags, OptimizerHints, Tree, TreeKind,
    Utf16String, Version,
};
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// The methods of one JS name, with their definitions.
type Alternatives = Vec<(SymbolId, TNodeId)>;

impl Gen<'_, '_> {
    /// Generates the dispatchers of the exposed methods `exposed` of the current non-native JS
    /// class, one per JS name in their order (dotty's `genJSClassDispatchers`): a JS property of
    /// a getter and a setter, else a JS method; none for an operator, which is an error. Refuses
    /// overloads and a property and a method of one name.
    pub fn gen_js_class_dispatchers(&mut self, exposed: Alternatives) -> Result<Vec<JsMethodPropDef>> {
        let mut names: Vec<(String, bool, Alternatives)> = Vec::new();
        for (m, dd) in exposed {
            let at = self.l.tpd.span(dd);
            let (name, prop) = match self.convention(m, at)? {
                Convention::Property(n) => (n, true),
                Convention::Method(n) => (n, false),
                _ => continue,
            };
            match names.iter_mut().find(|(n, ..)| *n == name) {
                Some((_, p, _)) if *p != prop => {
                    return unsupported(at, "a JS property and a JS method of one name on Scala.js");
                }
                Some((.., alts)) => alts.push((m, dd)),
                None => names.push((name, prop, vec![(m, dd)])),
            }
        }

        let mut out = Vec::new();
        for (name, prop, alts) in names {
            self.check_no_inherited_alternative(&name, &alts)?;
            let outer = std::mem::take(&mut self.locals);
            let alts: Vec<_> = alts.into_iter().rev().collect();
            let def = match prop {
                true => self.gen_export_property(&name, &alts, false).map(JsMethodPropDef::Property),
                false => self.gen_export_method(&name, &alts, false).map(JsMethodPropDef::Method),
            };
            self.locals = outer;
            out.push(def?);
        }
        Ok(out)
    }

    /// Refuses a method of JS name `name` that the current class inherits from a JS type besides
    /// `alts` (one of dotty's alternatives of `genJSClassDispatcher` that `alts` neither are nor
    /// override).
    fn check_no_inherited_alternative(&mut self, name: &str, alts: &[(SymbolId, TNodeId)]) -> Result<()> {
        let class = self.class.expect("a class");
        let at = self.l.tpd.span(alts[0].1);
        for base in self.l.u.linearization(class).into_iter().skip(1) {
            if !self.is_js_type(base) {
                continue;
            }
            let non_native = self.is_non_native_js_class(base);
            for d in self.l.u.symbol(base).decls.clone() {
                let sym = self.l.u.symbol(d);
                let member = sym.kind.is_term() && !self.l.u.is_module(d) && !self.l.u.is_constructor(d);
                let visible = if non_native { self.is_js_exposed(d) } else { !sym.is_private() };
                if !member || self.l.field_getter(d).is_some() || !visible {
                    continue;
                }
                let same_name = match self.convention(d, at)? {
                    Convention::Property(n) | Convention::Method(n) => n == name,
                    _ => false,
                };
                let d_name = self.l.u.symbol(d).name.clone();
                let d_erased = self.l.u.erased_method(d);
                let overridden = alts.iter().any(|&(a, _)| {
                    self.l.u.symbol(a).name == d_name && self.l.u.erased_method(a) == d_erased
                });
                if same_name && !overridden {
                    return unsupported(at, "an overload of a method of a JS super class on Scala.js");
                }
            }
        }
        Ok(())
    }

    /// Generates JS method `name` dispatching to `alts` in dotty's order, a static one calling
    /// them on their object if `static_` (dotty's `genExportMethod`). Refuses an overloaded
    /// `toString` with parameters.
    pub fn gen_export_method(
        &mut self,
        name: &str,
        alts: &[(SymbolId, TNodeId)],
        static_: bool,
    ) -> Result<JsMethodDef> {
        let mut overloads = Vec::new();
        for &(m, dd) in alts {
            let mut exported = Exported::of(self, m)?;
            exported.static_ = static_;
            overloads.push(Overload { exported, pos: self.pos_of(dd), at: self.l.tpd.span(dd), ctor: None });
        }
        if name == nme::TO_STRING && overloads.iter().all(|o| !o.exported.params.is_empty()) {
            return unsupported(
                overloads[0].at,
                "a `toString` with parameters of a non-native JS class on Scala.js",
            );
        }
        let pos = overloads[0].pos.clone();
        let refs: Vec<&Exported> = overloads.iter().map(|o| &o.exported).collect();
        let (args, rest_param, registry) = self.formal_args(&refs, &pos)?;
        let body = match overloads.as_slice() {
            [only] => self.gen_apply_for_exported(&only.exported, &registry, &only.pos.clone())?,
            _ => self.gen_overloads(&overloads, &registry, &pos)?,
        };
        Ok(JsMethodDef {
            flags: MemberFlags::default().with_namespace(namespace(static_)),
            name: Tree::new(TreeKind::StringLiteral(Utf16String::from(name)), pos.clone()),
            args,
            rest_param,
            body,
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos,
        })
    }

    /// Generates JS property `name` of the getter and the setter among `alts`, a static one if
    /// `static_` (dotty's `genExportProperty`).
    pub fn gen_export_property(
        &mut self,
        name: &str,
        alts: &[(SymbolId, TNodeId)],
        static_: bool,
    ) -> Result<JsPropertyDef> {
        let pos = self.pos_of(alts[0].1);
        let (getters, setters): (Vec<_>, Vec<_>) =
            alts.iter().partition(|&&(m, _)| self.l.u.erased_method(m).0.is_empty());
        if getters.len() > 1 || setters.len() > 1 {
            let at = self.l.tpd.span(alts[0].1);
            return unsupported(at, "overloaded JS properties on Scala.js");
        }
        let getter_body = match getters.first() {
            Some(&&(m, dd)) => {
                let mut exported = Exported::of(self, m)?;
                exported.static_ = static_;
                let registry = Registry { fixed: Vec::new(), rest: None };
                let at = self.pos_of(dd);
                Some(self.gen_apply_for_exported(&exported, &registry, &at)?)
            }
            None => None,
        };
        let setter_arg_and_body = match setters.first() {
            Some(&&(m, dd)) => {
                let mut exported = Exported::of(self, m)?;
                exported.static_ = static_;
                let arg = ir(LocalName::new(self.locals.fresh(Some(ARG))))?;
                let param = any_param(&arg, &pos);
                let registry = Registry { fixed: vec![arg], rest: None };
                let at = self.pos_of(dd);
                Some((param, self.gen_apply_for_exported(&exported, &registry, &at)?))
            }
            None => None,
        };
        Ok(JsPropertyDef {
            flags: MemberFlags::default().with_namespace(namespace(static_)),
            name: Tree::new(TreeKind::StringLiteral(Utf16String::from(name)), pos.clone()),
            getter_body,
            setter_arg_and_body,
            version: Version::Unversioned,
            pos,
        })
    }
}
