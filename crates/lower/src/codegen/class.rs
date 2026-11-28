// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenStat.scala
//! Classes, modules and traits with their methods (nscplugin's `genClass` and `genMethods`).

use super::Gen;
use crate::phases::function_classes::{erased_classes, erased_parent};
use crate::symbols::has;
use crate::{Result, unsupported};
use nir::{Attr, Defn, DefnKind};
use tasty::tags::{ABSTRACT, FINAL, PRIVATE};
use typer::tpd::{TNodeId, Template, Tree};

/// The classes without a superclass (nscplugin's `NObjectClass` and `RuntimePrimitiveTypes`).
const ROOT_CLASSES: [&str; 12] = [
    "scala.scalanative.runtime._Object",
    "scala.scalanative.runtime.PrimitiveBoolean",
    "scala.scalanative.runtime.PrimitiveChar",
    "scala.scalanative.runtime.PrimitiveByte",
    "scala.scalanative.runtime.PrimitiveShort",
    "scala.scalanative.runtime.PrimitiveInt",
    "scala.scalanative.runtime.PrimitiveLong",
    "scala.scalanative.runtime.PrimitiveFloat",
    "scala.scalanative.runtime.PrimitiveDouble",
    "scala.scalanative.runtime.PrimitiveUnit",
    "scala.scalanative.runtime.RawPtr",
    "scala.scalanative.runtime.RawSize",
];

impl Gen<'_, '_> {
    pub fn gen_class(&mut self, td: TNodeId) -> Result<()> {
        let sym = self.l.tpd.sym(td).expect("a class definition's symbol");
        self.class = Some(sym);
        let pos = self.pos_or(self.l.tpd.span(td), self.no_pos);
        if self.is_struct(sym) {
            return self.gen_struct(td, sym, pos);
        }
        if self.is_extern_type(sym) {
            return self.gen_extern_class(td, sym, pos);
        }
        let mut attrs = if has(self.l.u, sym, ABSTRACT) { vec![Attr::Abstract] } else { Vec::new() };
        if self.is_final_class(sym) {
            attrs.push(Attr::Final);
        }
        let attrs = self.class_attrs(sym, attrs);
        let name = self.type_name(sym);
        let traits = self.class_interfaces(sym);
        let kind = if self.l.u.is_static_module(sym) {
            DefnKind::Module { parent: self.class_parent(sym), traits }
        } else if self.l.u.is_trait(sym) {
            DefnKind::Trait { traits }
        } else {
            DefnKind::Class { parent: self.class_parent(sym), traits }
        };
        self.defns.push(Defn { name, attrs, pos, kind });
        if self.l.u.is_module_class(sym) {
            self.gen_lazy_handle_fields(sym, pos)?;
        }
        self.gen_lazy_handle_accessors(sym, pos)?;
        let Tree::TypeDef { rhs: template, .. } = *self.l.tpd.tree(td) else {
            unreachable!("a class definition")
        };
        self.gen_class_fields(sym, template, pos);
        self.gen_companion_static_fields(sym, pos);
        self.lambdas = 0;
        self.gen_methods(td)?;
        self.gen_exports(td, sym)?;
        let closures = std::mem::take(&mut self.closures);
        self.defns.extend(closures);
        self.gen_reflective_instantiation(td, sym)?;
        self.gen_mirror_class(sym, pos);
        Ok(())
    }

    /// The superclass of `c`, `java.lang.Object` for none; none for `java.lang.Object` and the
    /// runtime's primitive types.
    fn class_parent(&mut self, c: tasty::SymbolId) -> Option<nir::GlobalId> {
        if ROOT_CLASSES.contains(&self.l.u.full_name(c).as_str()) {
            return None;
        }
        let parents = self.l.u.parents(c);
        let defn = self.l.u.defn();
        let superclass = parents
            .first()
            .and_then(|&p| self.l.u.class_symbol(p))
            .filter(|&s| !self.l.u.is_trait(s) && Some(s) != defn.any_val)
            .unwrap_or(defn.object);
        Some(self.type_name(superclass))
    }

    /// Determines whether class `c` is final in NIR: a class, not a trait, declared final, an
    /// object's or anonymous (nscplugin's `isFinalClass`).
    pub fn is_final_class(&self, c: tasty::SymbolId) -> bool {
        !self.l.u.is_trait(c)
            && (has(self.l.u, c, FINAL) || self.l.is_object_class(c) || self.l.is_anonymous_class(c))
    }

    /// Determines whether method `m` of the class being generated is final in NIR: private,
    /// final, a constructor, an object's accessor or a member of a final class (nscplugin's
    /// `isFinalMethod` over dotty's `isEffectivelyFinal`).
    pub fn is_final_method(&self, m: tasty::SymbolId) -> bool {
        has(self.l.u, m, PRIVATE)
            || has(self.l.u, m, FINAL)
            || self.l.u.is_constructor(m)
            || self.l.u.symbol(m).name == names::nme::STATIC_CONSTRUCTOR
            || self.l.u.is_module(m)
            || self.class.is_some_and(|c| self.is_final_class(c))
    }

    pub fn class_interfaces(&mut self, c: tasty::SymbolId) -> Vec<nir::GlobalId> {
        let parents = self.l.u.parents(c);
        let classes: Vec<_> = parents.into_iter().filter_map(|p| self.l.u.class_symbol(p)).collect();
        let erased = |s| matches!(self.l.u.full_name(s).as_str(), "scala.caps.Pure" | "scala.Matchable");
        let traits: Vec<_> = classes.into_iter().filter(|&s| self.l.u.is_trait(s) && !erased(s)).collect();
        let traits = traits.into_iter().map(|t| erased_parent(self.l, t)).collect();
        erased_classes(self.l, traits).into_iter().map(|t| self.type_name(t)).collect()
    }

    fn gen_methods(&mut self, td: TNodeId) -> Result<()> {
        let Some(Template { constr, body, .. }) = self.l.tpd.class_template(td) else {
            return unsupported(self.l.tpd.span(td), "a type definition that is not a class");
        };
        let stats: Vec<TNodeId> =
            std::iter::once(constr).chain(self.l.tpd.items(body).iter().copied()).collect();
        let first = self.defns.len();
        for stat in stats {
            match self.l.tpd.tree(stat) {
                Tree::DefDef { .. } => {
                    let defn = self.gen_method(stat)?;
                    self.defns.push(defn);
                    for bridge in self.interface_bridges(stat)? {
                        let defn = self.gen_method(bridge)?;
                        self.defns.push(defn);
                    }
                }
                Tree::TypeDef { .. } | Tree::ValDef { .. } | Tree::Import { .. } => {}
                _ => return unsupported(self.l.tpd.span(stat), "statements in a class body"),
            }
        }
        let existing: Vec<nir::GlobalId> = self.defns[first..].iter().map(|d| d.name).collect();
        let forwarders = self.static_method_forwarders(&existing);
        self.defns.extend(forwarders);
        Ok(())
    }
}
