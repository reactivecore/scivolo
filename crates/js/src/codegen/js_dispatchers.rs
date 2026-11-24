// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The JS methods and properties of a non-native JS class calling its exposed methods (dotty's
//! `genJSClassDispatchers`, `genExportMethod`, `genExportProperty`).

use super::js_dispatch::{ARG, Exported, Registry, any_param, js_this};
use super::js_types::Convention;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    JsMethodDef, JsMethodPropDef, JsPropertyDef, LocalIdent, LocalName, MemberFlags, MemberNamespace,
    OptimizerHints, Position, Tree, TreeKind, Utf16String, Version,
};
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// The base of the locals of the Scala arguments of a dispatcher.
const PREP: &str = "prep";

/// The methods of one JS name, with their definitions.
type Alternatives = Vec<(SymbolId, TNodeId)>;

impl Gen<'_, '_> {
    /// Generates the dispatchers of the exposed methods `exposed` of the current non-native JS
    /// class, one per JS name in their order (dotty's `genJSClassDispatchers`): a JS property of
    /// a getter and a setter, else a JS method. Refuses overloads, a property and a method of
    /// one name, and operators.
    pub fn gen_js_class_dispatchers(&mut self, exposed: Alternatives) -> Result<Vec<JsMethodPropDef>> {
        let mut names: Vec<(String, bool, Alternatives)> = Vec::new();
        for (m, dd) in exposed {
            let at = self.l.tpd.span(dd);
            let (name, prop) = match self.convention(m, at)? {
                Convention::Property(n) => (n, true),
                Convention::Method(n) => (n, false),
                _ => {
                    return unsupported(
                        at,
                        "an operator, `apply` or bracket member of a non-native JS class",
                    );
                }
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
            let outer = std::mem::take(&mut self.locals);
            let def = match prop {
                true => self.gen_export_property(&name, &alts).map(JsMethodPropDef::Property),
                false => self.gen_export_method(&name, &alts).map(JsMethodPropDef::Method),
            };
            self.locals = outer;
            out.push(def?);
        }
        Ok(out)
    }

    /// Generates JS method `name` calling the only one of `alts` (dotty's `genExportMethod`).
    fn gen_export_method(&mut self, name: &str, alts: &[(SymbolId, TNodeId)]) -> Result<JsMethodDef> {
        let &[(m, dd)] = alts else {
            return unsupported(
                self.l.tpd.span(alts[1].1),
                "overloaded methods of a non-native JS class on Scala.js",
            );
        };
        let pos = self.pos_of(dd);
        let exported = Exported::of(self, m)?;
        let (args, rest_param, registry) = self.formal_args(&exported, &pos)?;
        let body = self.gen_apply_for_exported(&exported, &registry, &pos)?;
        Ok(JsMethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::Public),
            name: Tree::new(TreeKind::StringLiteral(Utf16String::from(name)), pos.clone()),
            args,
            rest_param,
            body,
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos,
        })
    }

    /// Generates JS property `name` of the getter and the setter among `alts` (dotty's
    /// `genExportProperty`).
    fn gen_export_property(&mut self, name: &str, alts: &[(SymbolId, TNodeId)]) -> Result<JsPropertyDef> {
        let pos = self.pos_of(alts[alts.len() - 1].1);
        let (getters, setters): (Vec<_>, Vec<_>) =
            alts.iter().partition(|&&(m, _)| self.l.u.erased_method(m).0.is_empty());
        if getters.len() > 1 || setters.len() > 1 {
            let at = self.l.tpd.span(alts[1].1);
            return unsupported(at, "overloaded properties of a non-native JS class on Scala.js");
        }
        let getter_body = match getters.first() {
            Some(&&(m, dd)) => {
                let exported = Exported::of(self, m)?;
                let registry = Registry { fixed: Vec::new(), rest: None };
                let at = self.pos_of(dd);
                Some(self.gen_apply_for_exported(&exported, &registry, &at)?)
            }
            None => None,
        };
        let setter_arg_and_body = match setters.first() {
            Some(&&(m, dd)) => {
                let exported = Exported::of(self, m)?;
                let arg = ir(LocalName::new(self.locals.fresh(Some(ARG))))?;
                let param = any_param(&arg, &pos);
                let registry = Registry { fixed: vec![arg], rest: None };
                let at = self.pos_of(dd);
                Some((param, self.gen_apply_for_exported(&exported, &registry, &at)?))
            }
            None => None,
        };
        Ok(JsPropertyDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::Public),
            name: Tree::new(TreeKind::StringLiteral(Utf16String::from(name)), pos.clone()),
            getter_body,
            setter_arg_and_body,
            version: Version::Unversioned,
            pos,
        })
    }

    /// Calls `exported` on `this` with the Scala arguments of the JS arguments of `registry`, each
    /// in a local, its result boxed (dotty's `genApplyForSingleExportedNonJSSuperCall`).
    fn gen_apply_for_exported(
        &mut self,
        exported: &Exported,
        registry: &Registry,
        pos: &Position,
    ) -> Result<Tree> {
        let mut stats = Vec::new();
        let mut refs = Vec::new();
        for i in 0..exported.params.len() {
            let rhs = self.gen_scala_arg((exported, i), registry, &refs, pos)?;
            let name = ir(LocalName::new(self.locals.fresh(Some(&format!("{PREP}{i}")))))?;
            let vtpe = rhs.tpe();
            refs.push(Tree::new(TreeKind::VarRef { name: name.clone(), tpe: vtpe.clone() }, pos.clone()));
            let name = LocalIdent { name, pos: pos.clone() };
            let def =
                TreeKind::VarDef { name, original_name: None, vtpe, mutable: false, rhs: Box::new(rhs) };
            stats.push(Tree::new(def, pos.clone()));
        }

        let call =
            self.apply_static(exported.sym, std::iter::once(js_this(pos)).chain(refs).collect(), pos)?;
        let result = self.l.u.erased_method(exported.sym).1;
        stats.push(super::boxes::boxed(call, &result, pos));
        Ok(Tree::block(stats, pos.clone()))
    }
}
