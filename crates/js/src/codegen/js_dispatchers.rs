// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The JS methods and properties of a non-native JS class calling its exposed methods (dotty's
//! `genJSClassDispatchers`, `genExportMethod`, `genExportProperty`).

use super::js_dispatch::{ARG, Exported, Registry, any_param};
use super::js_export_calls::namespace;
use super::js_overloads::Overload;
use super::js_types::Convention;
use super::{Gen, ir};
use lower::Result;
use names::nme;
use sjsir::{
    JsMethodDef, JsMethodPropDef, JsPropertyDef, LocalName, MemberFlags, OptimizerHints, Position, Tree,
    TreeKind, Utf16String, Version,
};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// The methods of one JS name, with their definitions.
type Alternatives = Vec<(SymbolId, TNodeId)>;

impl Gen<'_, '_> {
    /// Generates the dispatchers of the exposed methods `exposed` of the current non-native JS
    /// class, one per JS name in their order (dotty's `genJSClassDispatchers`): a JS property of
    /// a getter and a setter, else a JS method, also over the methods of its JS super classes of
    /// the name; none for an operator, which is an error; the getters of exposed fields `fields`
    /// of a name counted among its alternatives. Refuses a property and a method of one name.
    pub fn gen_js_class_dispatchers(
        &mut self,
        exposed: Alternatives,
        fields: &[(SymbolId, TNodeId)],
    ) -> Result<Vec<JsMethodPropDef>> {
        let mut names: Vec<(String, bool, Alternatives)> = Vec::new();
        for (m, dd) in exposed {
            let at = self.l.tpd.span(dd);
            let (name, prop) = match self.convention(m, at)? {
                Convention::Property(n) => (n, true),
                Convention::Method(n) => (n, false),
                _ => continue,
            };
            match names.iter_mut().find(|(n, ..)| *n == name) {
                Some((_, p, alts)) if *p != prop => {
                    let class = self.class.expect("a class");
                    let first = self.l.tpd.span(alts[0].1);
                    let message = format!(
                        "Conflicting properties and methods for {}::Literal({name}).",
                        self.l.u.full_name(class)
                    );
                    self.l.report_error(first, message);
                }
                Some((.., alts)) => alts.push((m, dd)),
                None => names.push((name, prop, vec![(m, dd)])),
            }
        }

        let mut out = Vec::new();
        for (name, prop, alts) in names {
            self.check_field_getters((&name, prop), &alts, fields)?;
            let inherited = self.inherited_alternatives(&name, &alts, prop)?;
            let outer = std::mem::take(&mut self.locals);
            let alts: Vec<_> = alts.into_iter().rev().chain(inherited).collect();
            let def = match prop {
                true => self.gen_export_property(&name, &alts, false).map(JsMethodPropDef::Property),
                false => self.gen_export_method(&name, &alts, false).map(JsMethodPropDef::Method),
            };
            self.locals = outer;
            out.push(def?);
        }
        Ok(out)
    }

    /// Generates JS method `name` dispatching to `alts` in dotty's order, a static one calling
    /// them on their object if `static_` (dotty's `genExportMethod`); `Any.toString` first among
    /// alternatives named `toString` that all take parameters.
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
        let pos = overloads[0].pos.clone();
        if name == nme::TO_STRING && overloads.iter().all(|o| !o.exported.params.is_empty()) {
            let any = self.l.u.defn().any;
            let to_string = self.l.u.decls_named(any, nme::TO_STRING)[0];
            let mut exported = Exported::of(self, to_string)?;
            exported.static_ = static_;
            overloads.insert(0, Overload { exported, pos: Position::none(), at: Span::NONE, ctor: None });
        }
        let refs: Vec<&Exported> = overloads.iter().map(|o| &o.exported).collect();
        let (args, rest_param, registry) = self.formal_args(&refs, &pos)?;
        let outer = self.dispatch_name.replace(name.to_owned());
        let body = match overloads.as_slice() {
            [only] => self.gen_apply_for_exported(&only.exported, &registry, &only.pos.clone()),
            _ => self.gen_overloads(&overloads, &registry, &pos),
        };
        self.dispatch_name = outer;
        let body = body?;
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

    /// Reports that JS cannot tell apart the overloads at `group` of `alts` of JS method `name`
    /// (dotty's `reportCannotDisambiguateError`), at the last of them the current class defines,
    /// else at the class.
    pub fn report_cannot_disambiguate(&mut self, name: &str, alts: &[(SymbolId, Span)]) {
        let class = self.class.expect("a class");
        let syms: Vec<SymbolId> = alts.iter().map(|&(s, _)| s).collect();
        let own = alts.iter().filter(|&&(s, _)| self.l.u.symbol(s).owner == Some(class));
        let at = own.map(|&(_, at)| at).max_by_key(|s| s.point());
        let at =
            at.or_else(|| self.unit_classes.get(&class).map(|&td| self.l.tpd.span(td))).unwrap_or(Span::NONE);
        let first = self.l.u.symbol(syms[0]).name.clone();
        let kind = match self.is_js_property(syms[0]) {
            true if first.ends_with(names::name_kinds::SETTER_SUFFIX) => "setter",
            true => "getter",
            false => "method",
        };
        let full_kind = if self.is_js_type(class) { kind.to_owned() } else { format!("exported {kind}") };
        let mut infos: Vec<String> =
            syms.iter().map(|&s| super::erased_text::erased_info(self.l, s)).collect();
        infos.sort();
        let message = format!(
            "Cannot disambiguate overloads for {full_kind} {name} with types\n  {}",
            infos.join("\n  ")
        );
        self.l.report_error(at, message);
    }

    /// Generates JS property `name` of the getter and the setter among `alts`, a static one if
    /// `static_` (dotty's `genExportProperty`); the property and its setter's parameter at the
    /// bare span of the first, its name at its position.
    pub fn gen_export_property(
        &mut self,
        name: &str,
        alts: &[(SymbolId, TNodeId)],
        static_: bool,
    ) -> Result<JsPropertyDef> {
        let pos = self.bare_span_pos(alts[0].1);
        let name_pos = self.pos_of(alts[0].1);
        let (getters, setters): (Vec<_>, Vec<_>) =
            alts.iter().partition(|&&(m, _)| self.l.u.erased_method(m).0.is_empty());
        let spanned = |g: &Self, alts: &[&(SymbolId, TNodeId)]| -> Vec<(SymbolId, Span)> {
            alts.iter().map(|&&(m, t)| (m, g.l.tpd.span(t))).collect()
        };
        if getters.len() > 1 {
            let all: Vec<&(SymbolId, TNodeId)> = alts.iter().collect();
            let all = spanned(self, &all);
            self.report_cannot_disambiguate(name, &all);
        } else if setters.len() > 1 {
            let setters = spanned(self, &setters);
            self.report_cannot_disambiguate(name, &setters);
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
            name: Tree::new(TreeKind::StringLiteral(Utf16String::from(name)), name_pos),
            getter_body,
            setter_arg_and_body,
            version: Version::Unversioned,
            pos,
        })
    }
}
