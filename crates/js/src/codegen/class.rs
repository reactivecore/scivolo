// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The definition of a class, trait or object (dotty's `genScalaClass`, `genInterface`).

use super::{Gen, ir, unsupported};
use lower::Result;
use names::nme;
use sjsir::{ClassDef, ClassIdent, ClassKind, ClassName, MethodDef, OptimizerHints, Position};
use std::collections::HashMap;
use tasty::SymbolId;
use tasty::tags::{ENUM, STATIC};
use typer::tpd::{TNodeId, Tree};

/// The annotations of JS interop on Scala classes and members that are refused.
const JS_ANNOTATIONS: [&str; 1] = ["scala.scalajs.reflect.annotation.EnableReflectiveInstantiation"];

impl Gen<'_, '_> {
    /// Generates class definition `td`, a native JS type's without members, and the class of the
    /// static forwarders of a top-level object without companion; nothing for the primitives and
    /// `Array`. Refuses reflective instantiation and `@static` fields.
    pub fn gen_class(&mut self, td: TNodeId) -> Result<(Option<ClassDef>, Option<ClassDef>)> {
        let sym = self.l.tpd.sym(td).expect("a class definition's symbol");
        let primitive = sym == self.l.u.defn().unit || self.l.primitive_of_class(sym).is_some();
        if primitive || self.l.is_known(sym, lower::Known::Array) {
            return Ok((None, None));
        }
        let (span, js) = (self.l.tpd.span(td), self.is_js_type(sym));
        self.check_js_annotations(sym, td)?;
        self.file = self.l.sources.index(span.point());
        self.class = Some(sym);
        self.delambdafy = HashMap::new();
        let pos = self.pos(span);
        if self.is_non_native_js_class(sym) {
            let mut class = self.gen_non_native_js_class(td, sym, &pos)?;
            ir(sjsir::hash_class_def(&mut class))?;
            return Ok((Some(class), None));
        }
        let methods = if js { Vec::new() } else { self.gen_members(td)? };
        let (mut class, forwarder_class) = match self.l.u.is_trait(sym) {
            _ if js => (self.gen_raw_js_class_data(sym, span, &pos)?, None),
            true => (self.gen_interface(sym, methods, &pos)?, None),
            false => self.gen_scala_class((td, sym), methods, &pos)?,
        };
        class.js_native_members = std::mem::take(&mut self.native_members);
        ir(sjsir::hash_class_def(&mut class))?;
        Ok((Some(class), forwarder_class))
    }

    /// Generates the methods of class definition `td`, keeping the bodies of its lambdas
    /// (dotty's `collectValOrDefDefs` and its uses).
    fn gen_members(&mut self, td: TNodeId) -> Result<Vec<MethodDef>> {
        let template = self.l.tpd.class_template(td).expect("a class template");
        let stats = std::iter::once(template.constr).chain(self.l.tpd.items(template.body).to_vec());
        let mut defs = Vec::new();
        for stat in stats.collect::<Vec<_>>() {
            let static_field = matches!(self.l.tpd.tree(stat), Tree::ValDef { .. })
                && self.l.tpd.sym(stat).is_some_and(|f| self.is_scala_static_field(f));
            let class_init =
                self.l.tpd.sym(stat).is_some_and(|m| self.l.u.symbol(m).name == nme::STATIC_CONSTRUCTOR);
            if static_field || class_init {
                return unsupported(self.l.tpd.span(stat), "a @static field on Scala.js");
            }
            if self.add_js_native_member_def(stat, template.constr)? || self.is_ignorable_default_param(stat)
            {
                continue;
            }
            match self.l.tpd.tree(stat) {
                Tree::DefDef { .. } => {
                    let m = self.l.tpd.sym(stat).expect("a method's symbol");
                    match self.is_delambdafy_target(m) {
                        true => _ = self.delambdafy.insert(m, stat),
                        false => defs.push(stat),
                    }
                }
                Tree::ValDef { .. } | Tree::TypeDef { .. } | Tree::Import { .. } => {}
                _ => return unsupported(self.l.tpd.span(stat), "statements in a class body"),
            }
        }
        let mut methods = Vec::new();
        for dd in defs {
            methods.extend(self.gen_method(dd)?);
        }
        Ok(methods)
    }

    /// Tells whether field `f` is static but no enum value (a `@static` field, moved to its
    /// companion class).
    fn is_scala_static_field(&self, f: SymbolId) -> bool {
        let flags = self.l.u.symbol(f).flags;
        flags.has(STATIC) && !flags.has(ENUM)
    }

    fn gen_scala_class(
        &mut self,
        (td, sym): (TNodeId, SymbolId),
        mut methods: Vec<MethodDef>,
        pos: &Position,
    ) -> Result<(ClassDef, Option<ClassDef>)> {
        let name = self.class_ident(sym, pos)?;
        let original_name = self.original_class_name(sym);
        let (fields, static_getters) = self.gen_fields(td)?;
        let exports = self.gen_exports((sym, td))?;
        methods.extend(static_getters.into_iter().chain(self.export_initializer(sym, &exports.1, pos)?));
        methods.extend(self.dynamic_import_forwarder(sym, td, pos)?);
        let module = self.l.u.is_static_module(sym);
        let mut forwarder_class = None;
        if self.is_forwarder_candidate(sym) {
            match module {
                true if self.l.u.companion_class(sym).is_none() => {
                    let forwarders = self.gen_forwarders(sym, pos)?;
                    let name = name.name.as_str().strip_suffix('$').unwrap_or(name.name.as_str());
                    let name = ClassIdent { name: ir(ClassName::new(name))?, pos: pos.clone() };
                    let class = self.plain_class(name, original_name.clone(), forwarders, pos)?;
                    forwarder_class = (!class.methods.is_empty()).then_some(class);
                }
                true => {}
                false => {
                    let companion = self.l.u.companion_module(sym).and_then(|m| self.l.u.module_class(m));
                    if let Some(c) = companion {
                        methods.extend(self.gen_forwarders(c, pos)?);
                    }
                }
            }
        }
        let superclass = self.superclass(sym);
        let mut class = self.plain_class(name, original_name, methods, pos)?;
        class.kind = if module { ClassKind::ModuleClass } else { ClassKind::Class };
        class.super_class = Some(self.class_ident(superclass, pos)?);
        class.interfaces = self.interfaces(sym, pos)?;
        class.fields = fields;
        (class.js_method_props, class.top_level_export_defs) = exports;
        class.optimizer_hints = self.class_hints(sym);
        Ok((class, forwarder_class))
    }

    fn gen_interface(
        &mut self,
        sym: SymbolId,
        mut methods: Vec<MethodDef>,
        pos: &Position,
    ) -> Result<ClassDef> {
        let name = self.class_ident(sym, pos)?;
        let original_name = self.original_class_name(sym);
        if self.is_forwarder_candidate(sym)
            && let Some(c) = self.l.u.companion_module(sym).and_then(|m| self.l.u.module_class(m))
        {
            methods.extend(self.gen_forwarders(c, pos)?);
        }
        let mut class = self.plain_class(name, original_name, methods, pos)?;
        class.kind = ClassKind::Interface;
        class.super_class = None;
        class.interfaces = self.interfaces(sym, pos)?;
        Ok(class)
    }

    /// Builds a class extending `Object` of `methods`.
    fn plain_class(
        &mut self,
        name: ClassIdent,
        original_name: sjsir::OriginalName,
        methods: Vec<MethodDef>,
        pos: &Position,
    ) -> Result<ClassDef> {
        let object = ClassIdent { name: ir(ClassName::new(sjsir::OBJECT_CLASS))?, pos: pos.clone() };
        Ok(ClassDef {
            name,
            original_name,
            kind: ClassKind::Class,
            js_class_captures: None,
            super_class: Some(object),
            interfaces: Vec::new(),
            js_super_class: None,
            js_native_load_spec: None,
            fields: Vec::new(),
            methods,
            js_constructor: None,
            js_method_props: Vec::new(),
            js_native_members: Vec::new(),
            top_level_export_defs: Vec::new(),
            optimizer_hints: OptimizerHints::default(),
            pos: pos.clone(),
        })
    }

    /// Refuses `@EnableReflectiveInstantiation` on class `sym` of definition
    /// `td` and on its members.
    fn check_js_annotations(&mut self, sym: SymbolId, td: TNodeId) -> Result<()> {
        let template = self.l.tpd.class_template(td).expect("a class template");
        let members =
            self.l.tpd.items(template.body).iter().filter_map(|&s| self.l.tpd.sym(s).map(|m| (s, m)));
        let members: Vec<(TNodeId, SymbolId)> =
            std::iter::once((td, sym)).chain(members.collect::<Vec<_>>()).collect();
        for (t, s) in members {
            if let Some(a) = JS_ANNOTATIONS.into_iter().find(|a| self.l.u.is_annotated(s, a)) {
                return unsupported(self.l.tpd.span(t), format!("JS interop annotation @{a}"));
            }
        }
        Ok(())
    }
}
