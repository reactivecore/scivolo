// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The alternatives of a JS class dispatcher its JS super classes define, called as JS super
//! calls (dotty's alternatives of `genJSClassDispatcher` and
//! `genApplyForSingleExportedJSSuperCall`).

use super::js_class_def::SUPER_CLASS_PARAM;
use super::js_dispatch::{Exported, Registry, js_this};
use super::js_names::JsName;
use super::js_types::Convention;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{LocalName, Position, Tree, TreeKind, TreeOrJsSpread, Type};
use syntax::ast::Span;
use tasty::{Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Gen<'_, '_> {
    /// Lists the methods of JS name `name` the current class inherits from its JS super classes
    /// that its own alternatives `alts`, a property if `prop`, do not override, most derived
    /// first, each with its definition in this unit or a node without span (dotty's members of
    /// `genJSClassDispatcher`). Reports an inherited property beside own methods, or an inherited
    /// method beside an own property, a `val` or `lazy val` among the properties, at the last own
    /// alternative, and then lists none.
    pub fn inherited_alternatives(
        &mut self,
        name: &JsName,
        alts: &[(SymbolId, TNodeId)],
        prop: bool,
    ) -> Result<Vec<(SymbolId, TNodeId)>> {
        let class = self.class.expect("a class");
        let site = self.l.u.this_type(class);
        let at = self.l.tpd.span(alts[0].1);
        let mut seen: Vec<SymbolId> = alts.iter().map(|&(a, _)| a).collect();
        let mut out = Vec::new();
        for base in self.l.u.linearization(class).into_iter().skip(1) {
            if !self.is_js_type(base) {
                continue;
            }
            let non_native = self.is_non_native_js_class(base);
            for d in self.l.u.symbol(base).decls.clone() {
                let sym = self.l.u.symbol(d);
                let member = matches!(sym.kind, Kind::Def | Kind::Val) && !self.l.u.is_constructor(d);
                let visible = if non_native { self.is_js_exposed(d) } else { !sym.is_private() };
                if !member || self.l.field_getter(d).is_some() || !visible {
                    continue;
                }
                let inherited_prop = match self.convention(d, at)? {
                    Convention::Property(n) if n == *name => true,
                    Convention::Method(n) if n == *name => false,
                    _ => continue,
                };
                if seen.iter().any(|&s| self.overrides(site, s, d)) {
                    continue;
                }
                if inherited_prop != prop {
                    let last = alts.last().map_or(at, |&(_, t)| self.l.tpd.span(t));
                    self.report_conflicting_properties(name, last);
                    return Ok(Vec::new());
                }
                seen.push(d);
                let def = self.definition_of(base, d);
                out.push((d, def));
            }
        }
        Ok(out)
    }

    /// Tells whether member `m` of `site` overrides inherited member `other` of the same name,
    /// also with another erased result (dotty's `matches`, the bridge left out of the members).
    fn overrides(&mut self, site: TypeId, m: SymbolId, other: SymbolId) -> bool {
        self.l.u.symbol(m).name == self.l.u.symbol(other).name && self.l.u.matches(site, m, other)
    }

    /// Finds the definition of member `m` of class `class` in this unit, else a node without span.
    pub fn definition_of(&mut self, class: SymbolId, m: SymbolId) -> TNodeId {
        let template = self.unit_classes.get(&class).and_then(|&td| self.l.tpd.class_template(td));
        let defs = template.map(|t| self.l.tpd.items(t.body).to_vec()).unwrap_or_default();
        let def = defs
            .into_iter()
            .find(|&d| matches!(self.l.tpd.tree(d), T::DefDef { .. }) && self.l.tpd.sym(d) == Some(m));
        def.unwrap_or_else(|| self.l.unit_literal(Span::NONE))
    }

    /// Calls inherited alternative `exported` as a JS super call with all JS arguments of
    /// `registry`, the rest spread, a getter as a super selection and a setter as an assignment
    /// to it (dotty's `genApplyForSingleExportedJSSuperCall`).
    pub fn gen_js_super_forward(
        &mut self,
        exported: &Exported,
        registry: &Registry,
        pos: &Position,
    ) -> Result<Tree> {
        let class = self.class.expect("a class");
        let tree = |kind| Tree::new(kind, pos.clone());
        let super_class = match self.is_nested_js_class(class) {
            true => {
                let name = LocalName::new(SUPER_CLASS_PARAM).expect("a local name");
                tree(TreeKind::VarRef { name, tpe: Type::Any })
            }
            false => {
                let superclass = self.superclass(class);
                self.load_js_constructor(superclass, Span::NONE, pos)?
            }
        };
        let arg = |n: &LocalName| tree(TreeKind::VarRef { name: n.clone(), tpe: Type::Any });
        let mut args: Vec<TreeOrJsSpread> =
            registry.fixed.iter().map(|n| TreeOrJsSpread::Tree(arg(n))).collect();
        if let Some(rest) = &registry.rest {
            args.push(TreeOrJsSpread::Spread { items: arg(rest), pos: pos.clone() });
        }
        let (name, prop) = match self.convention(exported.sym, Span::NONE)? {
            Convention::Method(n) => (n, false),
            Convention::Property(n) => (n, true),
            _ => return unsupported(Span::NONE, "a JS super call of an operator on Scala.js"),
        };
        let (name, super_class) = (Box::new(self.js_name_tree(&name, pos)?), Box::new(super_class));
        let receiver = Box::new(js_this(pos));
        if !prop {
            return Ok(tree(TreeKind::JsSuperMethodCall { super_class, receiver, method: name, args }));
        }

        let select = tree(TreeKind::JsSuperSelect { super_class, receiver, item: name });
        match args.pop() {
            Some(TreeOrJsSpread::Tree(value)) => {
                Ok(tree(TreeKind::Assign { lhs: Box::new(select), rhs: Box::new(value) }))
            }
            Some(TreeOrJsSpread::Spread { .. }) => unsupported(Span::NONE, "a spread to a JS setter"),
            None => Ok(select),
        }
    }
}
