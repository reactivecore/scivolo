// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The methods of a non-native JS class and the checks of how JS calls them (dotty's member loop
//! of `genNonNativeJSClass`, the JS class cases of `transformValOrDefDefInJSType`).

use super::Gen;
use super::js_names::JsName;
use super::js_types::Convention;
use lower::Result;
use sjsir::MethodDef;
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::{FIELDaccessor, LAZY};
use typer::tpd::{TNodeId, Tree as T};

/// The methods of a non-native JS class, its exposed methods and fields, each with the definition
/// giving its position, and its secondary constructors.
pub struct JsClassMembers {
    pub methods: Vec<MethodDef>,
    pub exposed: Vec<(SymbolId, TNodeId)>,
    pub exposed_fields: Vec<(SymbolId, TNodeId)>,
    pub constructors: Vec<TNodeId>,
}

impl Gen<'_, '_> {
    /// Generates the methods of non-native JS class definition `td` but its constructors, its
    /// abstract methods and the accessors of its exposed fields, keeping the bodies of its lambdas
    /// (dotty's member loop of `genNonNativeJSClass`); a lazy value's position is its field's, an
    /// object getter's (`$jsobject`) its object's.
    /// Refuses a value class JS gets from an exposed method.
    pub fn gen_js_class_members(&mut self, td: TNodeId) -> Result<JsClassMembers> {
        let template = self.l.tpd.class_template(td).expect("a class template");
        let items = self.l.tpd.items(template.body).to_vec();
        let mut defs = Vec::new();
        let mut exposed_fields = Vec::new();
        for &stat in &items {
            if let T::ValDef { .. } = self.l.tpd.tree(stat)
                && let Some(f) = self.l.tpd.sym(stat)
                && !self.l.u.symbol(f).flags.has(LAZY)
                && self.is_js_exposed(f)
            {
                exposed_fields.push((f, stat));
            }
            let T::DefDef { rhs, .. } = *self.l.tpd.tree(stat) else { continue };
            let m = self.l.tpd.sym(stat).expect("a method's symbol");
            match self.is_delambdafy_target(m) {
                true => _ = self.delambdafy.insert(m, stat),
                false => defs.push((stat, m, rhs)),
            }
        }

        let mut out = JsClassMembers {
            methods: Vec::new(),
            exposed: Vec::new(),
            exposed_fields,
            constructors: Vec::new(),
        };
        for (stat, m, rhs) in defs {
            if self.l.u.is_constructor(m) {
                out.constructors.push(stat);
                continue;
            }
            self.check_js_class_member(m, stat, rhs.is_some())?;
            let exposed = self.is_js_exposed(m);
            let flags = self.l.u.symbol(m).flags;
            let exposed_field = exposed && flags.has(FIELDaccessor) && !flags.has(LAZY);
            if exposed_field || rhs.is_none() || self.is_ignorable_default_param(stat) {
                continue;
            }
            out.methods.extend(self.gen_method(stat)?);
            if exposed {
                let field = self.l.lazy_field(m);
                let field_def =
                    items.iter().copied().find(|&s| field.is_some() && self.l.tpd.sym(s) == field);
                let object = match *self.l.tpd.tree(stat) {
                    T::DefDef { tpt, .. } if self.l.js_class_fields.contains_key(&m) => Some(tpt),
                    _ => None,
                };
                out.exposed.push((m, field_def.or(object).unwrap_or(stat)));
            }
        }
        Ok(out)
    }

    /// Reports the getters of exposed fields `fields` named `name` beside the methods `alts` of
    /// the name, a property if `prop` (dotty's alternatives of `genJSClassDispatcher`): as
    /// properties and methods of one name, or as getters JS cannot tell apart.
    pub fn check_field_getters(
        &mut self,
        (name, prop): (&JsName, bool),
        alts: &[(SymbolId, TNodeId)],
        fields: &[(SymbolId, TNodeId)],
    ) -> Result<()> {
        let mut named = Vec::new();
        for &(f, vd) in fields {
            if self.field_js_name_of(f)? == *name {
                named.push((self.l.field_getter(f).unwrap_or(f), self.l.tpd.span(vd)));
            }
        }
        if named.is_empty() {
            return Ok(());
        }

        if !prop {
            let first = self.l.tpd.span(alts[0].1);
            self.report_conflicting_properties(name, first);
        } else if alts.iter().any(|&(m, _)| self.l.u.erased_method(m).0.is_empty()) {
            let mut all: Vec<(SymbolId, Span)> = alts.iter().map(|&(m, t)| (m, self.l.tpd.span(t))).collect();
            all.extend(named);
            let display = self.display_js_name(name);
            self.report_cannot_disambiguate(&display, &all);
        }
        Ok(())
    }

    /// Reports at `at` that the current class has both properties and methods of JS name `name`
    /// (dotty's error of `genJSClassDispatcher`).
    pub fn report_conflicting_properties(&mut self, name: &JsName, at: Span) {
        let class = self.class.expect("a class");
        let full = self.l.u.full_name(class);
        let shown = self.shown_js_name(name);
        self.l.report_error(at, format!("Conflicting properties and methods for {full}::{shown}."));
    }

    /// Reports dotty's error on how JS calls member `m` defined by `stat`, `concrete` or not, of a
    /// non-native JS class (dotty's `transformValOrDefDefInJSType`): an `apply` method, a bracket
    /// access or call, an operator, each without `@JSName`; a parameterless `apply` is the lowering's
    /// error.
    fn check_js_class_member(&mut self, m: SymbolId, stat: TNodeId, concrete: bool) -> Result<()> {
        let at = self.l.tpd.span(stat);
        let message = match self.convention(m, at)? {
            Convention::Call if self.is_parameterless(m) => return Ok(()),
            Convention::Call if concrete => {
                "A non-native JS class cannot declare a concrete method named `apply` without `@JSName`"
            }
            Convention::Call => {
                "A non-native JS type can only declare an abstract method named `apply` without `@JSName` if it is the SAM of a trait that extends js.Function"
            }
            Convention::BracketAccess => "@JSBracketAccess is not allowed in non-native JS classes",
            Convention::BracketCall => "@JSBracketCall is not allowed in non-native JS classes",
            Convention::Unary(_) => {
                "A non-native JS class cannot declare a method named like a unary operation without `@JSName`"
            }
            Convention::Binary(_) => {
                "A non-native JS class cannot declare a method named like a binary operation without `@JSName`"
            }
            Convention::Method(_) | Convention::Property(_) => return Ok(()),
        };
        self.l.report_error(at, message);
        Ok(())
    }
}
