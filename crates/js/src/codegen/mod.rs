// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Scala.js IR from the lowered trees: a port of dotty's `JSCodeGen` for Scala classes, traits and
//! objects, and their uses of native JS types.

mod apply;
mod args;
mod assigns;
mod binary;
mod boxes;
mod casts;
mod class;
mod class_info;
mod control;
mod default_getters;
mod delambdafy;
mod encode;
mod equality;
mod erased_text;
mod expr;
mod fields;
mod forwarders;
mod hash_order;
mod hashes;
mod ident_prefix;
mod js_anon_classes;
mod js_anon_parts;
mod js_args;
mod js_calls;
mod js_class_def;
mod js_class_members;
mod js_class_values;
mod js_classes;
mod js_constructor;
mod js_ctor_dispatch;
mod js_ctor_parts;
mod js_ctor_tree;
mod js_dispatch;
mod js_dispatchers;
mod js_dynamic_imports;
mod js_export_calls;
mod js_export_property;
mod js_exported_fields;
mod js_exports;
mod js_globals;
mod js_inherited_exports;
mod js_members;
mod js_names;
mod js_new;
mod js_overloads;
mod js_primitives;
mod js_special;
mod js_static_exports;
mod js_super_dispatch;
mod js_top_level_exports;
mod js_type_tests;
mod js_types;
mod js_value_boxes;
mod lambda_kinds;
mod lambdas;
mod link_time;
mod locals;
mod method;
mod method_calls;
mod ops;
mod original_names;
mod positions;
mod reflective;
mod reflective_instantiation;
mod refs;
mod tries;

use crate::Output;
use crate::settings::Settings;
use locals::LocalNames;
use lower::{Lower, Result, Unsupported};
use sjsir::ClassDef;
use std::collections::{HashMap, HashSet};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// The state of the generation of one unit's classes.
pub struct Gen<'l, 'a> {
    l: &'l mut Lower<'a>,
    /// The Scala.js settings, with the URI of each file of the unit.
    settings: &'l Settings,
    /// The index of the file of the class being generated.
    file: usize,
    /// The class being generated.
    class: Option<SymbolId>,
    /// The method being generated (dotty's `currentMethodSym`).
    method: Option<SymbolId>,
    /// The local standing for `this` in an inlined body (dotty's `thisLocalVarName`).
    this_local: Option<String>,
    /// Whether the module instance is stored (dotty's `isModuleInitialized`).
    module_initialized: bool,
    /// The names of the current local name scope.
    locals: LocalNames,
    /// The lambda bodies of the class being generated (dotty's `delambdafyTargetDefDefs`).
    delambdafy: HashMap<SymbolId, TNodeId>,
    /// The lambda bodies anonymous classes call, which stay methods.
    anon_class_targets: HashSet<SymbolId>,
    /// The `js.async` lambda bodies allowing `js.await` (dotty's `methodsAllowingJSAwait`).
    await_methods: HashSet<SymbolId>,
    /// The locals of lifted JS default arguments (dotty's `undefinedDefaultParams`).
    undefined_default_params: HashSet<SymbolId>,
    /// Whether each class asked about is a JS type.
    js_types: HashMap<SymbolId, bool>,
    /// The native JS defs of the class being generated.
    native_members: Vec<sjsir::JsNativeMemberDef>,
    /// The JS class value a `new` of a nested JS class makes (dotty's `contextualJSClassValue`).
    contextual_js_class: Option<sjsir::Tree>,
    /// The JS name of the exported method whose overload dispatch is being generated.
    dispatch_name: Option<String>,
    /// The class captures of the JS constructor being generated, by the parameter they set.
    js_class_captures: Vec<(SymbolId, sjsir::ParamDef)>,
    /// The IR names of the JS types the unit defines.
    unit_js_classes: HashSet<String>,
    /// The definitions of the classes of the unit.
    unit_classes: HashMap<SymbolId, TNodeId>,
    /// The local of the instance of the anonymous JS class being generated.
    anon_self: Option<String>,
    /// The classes generated where their instances are created (dotty's `generatedClasses`).
    generated: Vec<ClassDef>,
}

/// Generates the Scala.js IR files of lowered unit `root` (dotty's `genCompilationUnit`): a file
/// per class, trait and object, then one per class of static forwarders of a top-level object
/// without companion class.
pub fn unit(l: &mut Lower, root: TNodeId, settings: &Settings) -> Result<Vec<Output>> {
    let mut g = Gen {
        l,
        settings,
        file: 0,
        class: None,
        method: None,
        this_local: None,
        module_initialized: false,
        locals: LocalNames::default(),
        delambdafy: HashMap::new(),
        anon_class_targets: HashSet::new(),
        await_methods: HashSet::new(),
        undefined_default_params: HashSet::new(),
        js_types: HashMap::new(),
        native_members: Vec::new(),
        contextual_js_class: None,
        dispatch_name: None,
        js_class_captures: Vec::new(),
        unit_js_classes: HashSet::new(),
        unit_classes: HashMap::new(),
        anon_self: None,
        generated: Vec::new(),
    };
    let mut class_defs = Vec::new();
    collect_classes(g.l, root, &mut class_defs);
    for &td in &class_defs {
        let c = g.l.tpd.sym(td).expect("a class definition's symbol");
        g.unit_classes.insert(c, td);
        if g.is_js_type(c) {
            let name = g.class_name(c)?;
            g.unit_js_classes.insert(name.as_str().to_owned());
        }
    }
    g.anon_class_targets = delambdafy::called_from_anonymous_classes(&g, &class_defs);
    let (mut classes, mut forwarder_classes) = (Vec::new(), Vec::new());
    let mut taken: Vec<String> = Vec::new();
    for td in class_defs {
        let c = g.l.tpd.sym(td).expect("a class definition's symbol");
        if g.l.is_left_out(c) {
            taken.push(g.class_name(c)?.as_str().to_lowercase());
            continue;
        }
        if g.is_nested_js_class(c) && g.l.is_anonymous_class(c) {
            continue;
        }
        let (class, forwarders) = lower::refusing_panics(g.l.tpd.span(td), "this class", || g.gen_class(td))?;
        classes.extend(class);
        forwarder_classes.extend(forwarders);
    }
    classes.append(&mut g.generated);
    let lower_name = |c: &ClassDef| c.name.name.as_str().to_lowercase();
    taken.extend(classes.iter().map(lower_name));
    forwarder_classes.retain(|c| !taken.contains(&lower_name(c)));
    classes.into_iter().chain(forwarder_classes).map(output).collect()
}

/// Collects the class definitions of `t` and of their bodies, outer ones first.
fn collect_classes(l: &Lower, t: TNodeId, out: &mut Vec<TNodeId>) {
    match *l.tpd.tree(t) {
        Tree::PackageDef { stats, .. } => l.tpd.items(stats).iter().for_each(|&s| collect_classes(l, s, out)),
        Tree::TypeDef { .. } if let Some(template) = l.tpd.class_template(t) => {
            out.push(t);
            l.tpd.items(template.body).iter().for_each(|&s| collect_classes(l, s, out));
        }
        _ => {}
    }
}

/// Serializes `class` into its `.sjsir` file, in the directories of its package.
fn output(class: ClassDef) -> Result<Output> {
    let path = format!("{}.sjsir", class.name.name.as_str().replace('.', "/"));
    Ok(Output { path, bytes: ir(sjsir::serialize(&class))? })
}

fn unsupported<T>(at: Span, what: impl Into<String>) -> Result<T> {
    Err(Unsupported::new(at, what))
}

/// Converts an error of the IR library into a refusal.
fn ir<T>(r: std::result::Result<T, sjsir::Error>) -> Result<T> {
    r.map_err(|e| Unsupported::new(Span::NONE, format!("{e} on Scala.js")))
}
