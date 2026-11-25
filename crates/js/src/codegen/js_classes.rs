// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//! The definitions of native JS classes, objects and traits (dotty's `genRawJSClassData`,
//! `computeJSNativeLoadSpecOfClass`, `defaultJSName`).

use super::js_types::JS_NAME_ANNOT;
use super::{Gen, unsupported};
use lower::{Result, load_spec_annotation};
use sjsir::{
    ClassDef, ClassKind, JsGlobalSpec, JsImportSpec, JsNativeLoadSpec, OptimizerHints, Position, Utf16String,
};
use syntax::ast::Span;
use tasty::SymbolId;

/// The annotation naming the global a native JS class or object is loaded from.
const JS_GLOBAL_ANNOT: &str = "scala.scalajs.js.annotation.JSGlobal";
/// The annotation importing a native JS class or object from a module.
const JS_IMPORT_ANNOT: &str = "scala.scalajs.js.annotation.JSImport";
/// The trait of `selectDynamic` and its kin, which the definition of a JS type does not list.
const SCALA_DYNAMIC: &str = "scala.Dynamic";

impl Gen<'_, '_> {
    /// Generates the definition of native JS type `sym` at `span` (dotty's `genRawJSClassData`):
    /// no members, and for a class or object where JS has it.
    pub fn gen_raw_js_class_data(&mut self, sym: SymbolId, span: Span, pos: &Position) -> Result<ClassDef> {
        let trait_ = self.l.u.is_trait(sym);
        let kind = match (trait_, self.l.u.is_module_class(sym)) {
            (true, _) => ClassKind::AbstractJsType,
            (false, true) => ClassKind::NativeJsModuleClass,
            (false, false) => ClassKind::NativeJsClass,
        };
        let super_class = match trait_ {
            true => None,
            false => {
                let superclass = self.superclass(sym);
                Some(self.class_ident(superclass, pos)?)
            }
        };
        let mut interfaces = Vec::new();
        for i in self.interfaces(sym, pos)? {
            if i.name.as_str() != SCALA_DYNAMIC {
                interfaces.push(i);
            }
        }
        let static_owner = self.l.u.symbol(sym).owner.is_some_and(|o| self.l.u.is_static_owner(o));
        let js_native_load_spec = match trait_ || self.is_global_scope(sym) || !static_owner {
            true => None,
            false => Some(self.native_load_spec(sym, span)?),
        };
        Ok(ClassDef {
            name: self.class_ident(sym, pos)?,
            original_name: self.original_class_name(sym),
            kind,
            js_class_captures: None,
            super_class,
            interfaces,
            js_super_class: None,
            js_native_load_spec,
            fields: Vec::new(),
            methods: Vec::new(),
            js_constructor: None,
            js_method_props: Vec::new(),
            js_native_members: Vec::new(),
            top_level_export_defs: Vec::new(),
            optimizer_hints: OptimizerHints::default(),
            pos: pos.clone(),
        })
    }

    /// Determines where JS has native class, object or def `sym` (dotty's
    /// `computeJSNativeLoadSpecOfInPhase`): its JS name in a native JS object, else its `@JSImport`
    /// or the path of its `@JSGlobal`, by default its name. Refuses a name this run has no literal
    /// of.
    pub fn native_load_spec(&mut self, sym: SymbolId, span: Span) -> Result<JsNativeLoadSpec> {
        let owner = self.l.u.symbol(sym).owner.expect("a definition's owner");
        if self.l.u.is_class(owner) && self.is_native_js(owner) {
            let name = Utf16String::from(self.js_name(sym, span)?.as_str());
            if self.is_global_scope(owner) {
                return Ok(JsNativeLoadSpec::Global(JsGlobalSpec { global_ref: name, path: Vec::new() }));
            }
            let mut spec = self.native_load_spec(owner, span)?;
            match &mut spec {
                JsNativeLoadSpec::Global(g) => g.path.push(name),
                JsNativeLoadSpec::Import(i) => i.path.push(name),
                JsNativeLoadSpec::ImportWithGlobalFallback(i, g) => {
                    i.path.push(name.clone());
                    g.path.push(name);
                }
            }
            return Ok(spec);
        }
        if self.l.u.is_annotated(sym, JS_IMPORT_ANNOT) {
            return self.import_load_spec(sym, span);
        }
        let annotation =
            self.l.u.annotations(sym).iter().copied().find(|&c| self.l.u.full_name(c) == JS_GLOBAL_ANNOT);
        let Some(annotation) = annotation else {
            return unsupported(span, "a native JS class or object without @JSGlobal on Scala.js");
        };
        let path = match self.l.u.annotation_strings(sym, annotation).first() {
            None => default_js_name(&self.l.u.symbol(sym).name),
            Some(Some(path)) => path.clone(),
            Some(None) => return unsupported(span, "The argument to @JSGlobal must be a literal string."),
        };
        Ok(JsNativeLoadSpec::Global(global_spec(&path)))
    }

    /// Determines the module and path of the `@JSImport` of native class, object or def `sym`,
    /// and its global fallback (dotty's `computeJSNativeLoadSpecOfInPhase`): the module's
    /// namespace for `JSImport.Namespace`, by default the name of `sym`. Refuses an annotation this
    /// run did not type.
    fn import_load_spec(&mut self, sym: SymbolId, span: Span) -> Result<JsNativeLoadSpec> {
        let Some(annot) = load_spec_annotation(self.l, sym, JS_IMPORT_ANNOT) else {
            return unsupported(span, "a native JS class or object of @JSImport of another run on Scala.js");
        };
        let Some(module) = annot.string(0) else {
            return unsupported(span, "The first argument to @JSImport must be a literal string.");
        };
        let path = match (annot.string(1), annot.args.len()) {
            (Some(name), _) => split_path(name),
            (None, 1) => split_path(&default_js_name(&self.l.u.symbol(sym).name)),
            (None, _) => Vec::new(),
        };
        let import = JsImportSpec { module: Utf16String::from(module), path };
        Ok(match annot.string(2) {
            Some(fallback) => JsNativeLoadSpec::ImportWithGlobalFallback(import, global_spec(fallback)),
            None => JsNativeLoadSpec::Import(import),
        })
    }

    /// Determines the JS name of `sym` (dotty's `jsName`): its `@JSName`, else its name; of the
    /// field of a JS class's value, the class's.
    pub fn js_name(&mut self, sym: SymbolId, span: Span) -> Result<String> {
        if let Some(&class) = self.l.js_class_fields.get(&sym) {
            return self.js_name(class, span);
        }
        if !self.l.u.is_annotated(sym, JS_NAME_ANNOT) {
            return Ok(default_js_name(&self.l.u.symbol(sym).name));
        }
        match self.l.u.annotation_literal(sym, JS_NAME_ANNOT) {
            Some(name) => Ok(name),
            None => unsupported(span, "a computed @JSName on Scala.js"),
        }
    }
}

/// The JS name of a class or object named `name` (dotty's `defaultJSName`): without the `$` of an
/// object's class.
fn default_js_name(name: &str) -> String {
    name.strip_suffix('$').unwrap_or(name).to_owned()
}

/// Splits property path `path` at its dots (dotty's `parsePath`).
fn split_path(path: &str) -> Vec<Utf16String> {
    path.split('.').map(Utf16String::from).collect()
}

/// Determines the global variable and property path of global path `path` (dotty's
/// `parseGlobalPath`).
fn global_spec(path: &str) -> JsGlobalSpec {
    let mut parts = split_path(path).into_iter();
    let global_ref = parts.next().expect("a global's name");
    JsGlobalSpec { global_ref, path: parts.collect() }
}
