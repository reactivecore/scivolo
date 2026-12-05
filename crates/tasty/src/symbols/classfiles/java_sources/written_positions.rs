//! Where the types of the signatures of the Java sources' classes are written: the offsets of
//! their type arguments.

use super::super::classpath::java_class;
use super::member_annotations::{class_symbol, member_of};
use super::syntax::{ArgKind, ClassKind, Method, Type, TypeParam};
use crate::symbols::{SymbolId, Universe};
use classfile::ACC_STATIC;

/// The written types of the signature of a Java source's class.
pub struct WrittenSignatures {
    pub class: SymbolId,
    /// The module class of its static members, if any.
    pub statics: Option<SymbolId>,
    /// The index of its Java source file in `JavaSources::files`.
    pub file: usize,
    /// The written type of each parent as `Universe::parents` lists them; empty where they differ.
    pub parents: Vec<WrittenType>,
    /// The written bound of each type parameter, not applied unless it has one.
    pub type_params: Vec<WrittenType>,
    /// Each member and the written types of its signature: a field's type; a method's type
    /// parameters' bounds, parameter types and result type.
    pub members: Vec<(SymbolId, Vec<WrittenType>)>,
}

/// The byte offsets of the type arguments of each application written in a type, outermost
/// first and then from left to right; `applied` if the type itself is one, the first.
#[derive(Clone, Default)]
pub struct WrittenType {
    pub applied: bool,
    pub applications: Vec<Vec<Option<u32>>>,
}

impl Universe {
    /// Enters the classes of the Java sources and determines the written types of their
    /// signatures, by class.
    pub fn java_source_signatures(&mut self) -> Vec<WrittenSignatures> {
        let Some(sources) = self.java_sources() else { return Vec::new() };
        let mut out = Vec::new();
        for at in sources.classes() {
            let Some(class) = class_symbol(self, &at.internal) else { continue };
            let statics = self.companion_module(class).and_then(|m| self.module_class(m));
            let c = at.class();
            let superclass = match (c.kind, &c.extends) {
                (ClassKind::Class, Some(t)) => written(t),
                _ => WrittenType::default(),
            };
            let mut parents: Vec<WrittenType> =
                std::iter::once(superclass).chain(c.implements.iter().map(written)).collect();
            if c.kind == ClassKind::Annotation {
                parents.push(WrittenType::default());
            }
            if parents.len() != self.parents(class).len() {
                parents.clear();
            }
            let mut members = Vec::new();
            if let Some(info) = java_class(self, &at.internal) {
                let fields = c.fields.iter().map(|f| vec![written(&f.ty)]);
                let signatures = fields.chain(c.methods.iter().map(method_types));
                for (types, m) in signatures.zip(info.fields.iter().chain(&info.methods)) {
                    let owner = if m.access & ACC_STATIC != 0 { statics } else { Some(class) };
                    members.extend(owner.and_then(|o| member_of(self, o, m)).map(|s| (s, types)));
                }
            }
            let type_params = c.type_params.iter().map(bound).collect();
            out.push(WrittenSignatures { class, statics, file: at.file, parents, type_params, members });
        }
        out
    }
}

/// The written types of the signature of method `m`: its type parameters' bounds, parameter
/// types and result type.
fn method_types(m: &Method) -> Vec<WrittenType> {
    let bounds = m.type_params.iter().map(bound);
    bounds.chain(m.params.iter().map(|(_, t)| written(t))).chain([written(&m.result)]).collect()
}

/// The written bound of type parameter `p`, not applied unless it has one.
fn bound(p: &TypeParam) -> WrittenType {
    match &p.bounds[..] {
        [t] => written(t),
        _ => WrittenType::default(),
    }
}

/// The offsets of the type arguments of the applications written in `t`.
fn written(t: &Type) -> WrittenType {
    let mut applications = Vec::new();
    collect(t, &mut applications);
    let applied = matches!(t, Type::Named(parts) if parts.last().is_some_and(|(_, args)| !args.is_empty()));
    WrittenType { applied, applications }
}

/// Appends the offsets of the arguments of the applications in `t` to `out`: an array as an
/// application of its element type, a qualified name's last part before the others.
fn collect(t: &Type, out: &mut Vec<Vec<Option<u32>>>) {
    let parts = match t {
        Type::Primitive(_) => return,
        Type::Array(e) => {
            out.push(vec![None]);
            return collect(e, out);
        }
        Type::Named(parts) => parts,
    };
    let Some((last, outer)) = parts.split_last() else { return };
    for (_, args) in std::iter::once(last).chain(outer) {
        if !args.is_empty() {
            out.push(args.iter().map(|a| a.at).collect());
        }
    }
    for (_, args) in outer.iter().chain([last]) {
        for a in args {
            if let ArgKind::Type(t) | ArgKind::Extends(t) | ArgKind::Super(t) = &a.kind {
                collect(t, out);
            }
        }
    }
}
