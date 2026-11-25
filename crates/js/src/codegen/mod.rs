// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/backend/sjs/JSPositions.scala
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
mod delambdafy;
mod encode;
mod equality;
mod expr;
mod fields;
mod forwarders;
mod hash_order;
mod hashes;
mod js_args;
mod js_calls;
mod js_class_def;
mod js_class_members;
mod js_classes;
mod js_constructor;
mod js_ctor_parts;
mod js_ctor_tree;
mod js_dispatch;
mod js_dispatchers;
mod js_export_calls;
mod js_exports;
mod js_globals;
mod js_members;
mod js_new;
mod js_overloads;
mod js_primitives;
mod js_type_tests;
mod js_types;
mod lambda_kinds;
mod lambdas;
mod locals;
mod method;
mod method_calls;
mod ops;
mod original_names;
mod reflective;
mod refs;
mod tries;

use crate::Output;
use locals::LocalNames;
use lower::{Lower, Result, Unsupported};
use sjsir::{ClassDef, Position};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// The state of the generation of one unit's classes.
pub struct Gen<'l, 'a> {
    l: &'l mut Lower<'a>,
    /// The URI of each file of the unit, by index, once computed.
    sources: Vec<Option<Arc<str>>>,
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
    /// The bodies of the lambdas of the class being generated, by method (dotty's
    /// `delambdafyTargetDefDefs`).
    delambdafy: HashMap<SymbolId, TNodeId>,
    /// The lambda bodies anonymous classes call, which stay methods.
    anon_class_targets: HashSet<SymbolId>,
    /// Whether each class asked about is a JS type.
    js_types: HashMap<SymbolId, bool>,
    /// The native JS defs of the class being generated.
    native_members: Vec<sjsir::JsNativeMemberDef>,
}

/// Generates the Scala.js IR files of lowered unit `root` (dotty's `genCompilationUnit`): a file
/// per class, trait and object, then one per class of static forwarders of a top-level object
/// without companion class.
pub fn unit(l: &mut Lower, root: TNodeId) -> Result<Vec<Output>> {
    let sources = vec![None; l.sources.files().len()];
    let mut g = Gen {
        l,
        sources,
        file: 0,
        class: None,
        method: None,
        this_local: None,
        module_initialized: false,
        locals: LocalNames::default(),
        delambdafy: HashMap::new(),
        anon_class_targets: HashSet::new(),
        js_types: HashMap::new(),
        native_members: Vec::new(),
    };
    let mut class_defs = Vec::new();
    collect_classes(g.l, root, &mut class_defs);
    g.anon_class_targets = delambdafy::called_from_anonymous_classes(&g, &class_defs);
    let (mut classes, mut forwarder_classes) = (Vec::new(), Vec::new());
    for td in class_defs {
        let (class, forwarders) = g.gen_class(td)?;
        classes.extend(class);
        forwarder_classes.extend(forwarders);
    }
    let lower_name = |c: &ClassDef| c.name.name.as_str().to_lowercase();
    let taken: Vec<String> = classes.iter().map(lower_name).collect();
    forwarder_classes.retain(|c| !taken.contains(&lower_name(c)));
    classes.into_iter().chain(forwarder_classes).map(output).collect()
}

/// Collects the class definitions of `t` and of their bodies, outer ones first.
fn collect_classes(l: &Lower, t: TNodeId, out: &mut Vec<TNodeId>) {
    match *l.tpd.tree(t) {
        Tree::PackageDef { stats, .. } => {
            l.tpd.items(stats).iter().for_each(|&s| collect_classes(l, s, out));
        }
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
    Err(Unsupported { at, what: what.into() })
}

/// Converts an error of the IR library into a refusal.
fn ir<T>(r: std::result::Result<T, sjsir::Error>) -> Result<T> {
    r.map_err(|e| Unsupported { at: Span::NONE, what: format!("{e} on Scala.js") })
}

/// Quotes the characters a URI path may not hold, as `java.net.URI` does.
fn uri_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        let quoted = c.is_ascii() && (c.is_ascii_control() || " \"#%<>?[\\]^`{|}".contains(c));
        match quoted {
            true => out.push_str(&format!("%{:02X}", c as u32)),
            false => out.push(c),
        }
    }
    out
}

impl Gen<'_, '_> {
    /// Converts `span` to an IR position at its point: absent for no span, read against the
    /// file of the current class for a span in another source (dotty's `span2irPos`).
    pub fn pos(&mut self, span: Span) -> Position {
        if !span.exists() {
            return Position::none();
        }
        let span = span.without_inlined_call();
        let (index, at) = match span.is_in_other_source() {
            true => (self.file, span.in_own_source().point()),
            false => {
                let index = self.l.sources.index(span.point());
                (index, self.l.sources.locate(span.point()).1)
            }
        };
        let file = self.l.sources.files()[index].1;
        let source = self.sources[index].get_or_insert_with(|| {
            let name = &file.name;
            Arc::from(if name.starts_with('/') { format!("file:{}", uri_path(name)) } else { uri_path(name) })
        });
        Position::new(source.clone(), file.offset_to_line(at) as i32, file.column(at) as i32)
    }

    /// Converts the span of tree `t` to an IR position.
    pub fn pos_of(&mut self, t: TNodeId) -> Position {
        let span = self.l.tpd.span(t);
        self.pos(span)
    }
}
