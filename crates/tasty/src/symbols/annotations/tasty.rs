//! The annotations of the symbols defined in TASTy, read from their trees' modifiers.

use crate::symbols::entries::{annotations, first_int, first_string, names_ref};
use crate::symbols::{FileId, SymbolId, Universe};
use crate::tags::{NAMEDARG, NEW, STRINGconst};
use crate::{Ast, NodeId, View, view};

/// How many aliases the type of an annotation is followed through for its meta-annotations.
const MAX_META_ALIASES: u32 = 64;

/// The type tree of the `new` constructor call `call` applies, if it is one.
fn created_type(ast: &Ast, mut call: NodeId) -> Option<NodeId> {
    loop {
        call = ast.deref(call);
        match view(ast, call) {
            View::Apply { fun, .. } | View::TypeApply { fun, .. } => call = fun,
            View::Select { qual, .. } => call = qual,
            _ => break,
        }
    }
    (ast.tag(call) == NEW).then(|| ast.kids(call).first().copied()).flatten()
}

/// Determines the file of the TASTy of definition `sym` and the modifiers of its tree there.
fn mods(u: &mut Universe, sym: SymbolId) -> Option<(FileId, Vec<NodeId>)> {
    let (file, id) = u.symbol(sym).tree?;
    let (ast, _) = u.file(file);
    let mods = match view(ast, id) {
        View::DefDef { parts, .. } => parts.mods,
        View::ValDef { mods, .. } | View::Param { mods, .. } | View::TypeDef { mods, .. } => mods,
        _ => return None,
    };
    Some((file, mods.to_vec()))
}

/// Determines the classes of the annotations on `sym` in its TASTy, in order, each with the
/// classes of the meta-annotations on the type its `new` creates, also through aliases.
pub fn metas(u: &mut Universe, sym: SymbolId) -> Vec<(SymbolId, Vec<SymbolId>)> {
    let Some((file, mods)) = mods(u, sym) else { return Vec::new() };
    let ast = u.file(file).0;
    let types: Vec<NodeId> =
        annotations(ast, &mods).map(|(ty, call)| created_type(ast, call).unwrap_or(ty)).collect();
    let mut out = Vec::new();
    for ty in types {
        let (mut t, mut metas) = (u.type_at(file, ty), Vec::new());
        for _ in 0..MAX_META_ALIASES {
            while let Some((inner, meta)) = u.annotated(t) {
                metas.extend(u.class_symbol(meta));
                t = inner;
            }
            match u.dealias_step(t) {
                next if next == t => break,
                next => t = next,
            }
        }
        out.extend(u.class_symbol(t).map(|c| (c, metas)));
    }
    out
}

/// Determines the constructor call of the first annotation of the class with full name `full`
/// on method or class `sym` in its TASTy.
pub fn call(u: &mut Universe, sym: SymbolId, full: &str) -> Option<(FileId, NodeId)> {
    let (file, mods) = mods(u, sym)?;
    let name = full.rsplit('.').next().unwrap_or(full);
    let (ast, names) = u.file(file);
    let named: Vec<_> = annotations(ast, &mods).filter(|&(ty, _)| names_ref(ast, names, ty, name)).collect();
    named.into_iter().find_map(|(ty, call)| {
        let t = u.type_at(file, ty);
        u.is_class_named(t, full).then_some((file, call))
    })
}

impl Universe {
    /// The first `Int` argument of the annotation of the class with full name `full` on method
    /// `sym` in its TASTy.
    pub fn annotation_int(&mut self, sym: SymbolId, full: &str) -> Option<i32> {
        let (file, call) = call(self, sym, full)?;
        first_int(self.file(file).0, call)
    }

    /// The first string argument of the annotation of the class with full name `full` on method
    /// `sym` in its TASTy.
    pub fn annotation_string(&mut self, sym: SymbolId, full: &str) -> Option<String> {
        let (file, call) = call(self, sym, full)?;
        let (ast, names) = self.file(file);
        first_string(ast, names, call)
    }

    /// Collects the arguments of the annotation of the class with full name `full` on `sym` in
    /// its TASTy: each one's string if it is a string literal.
    pub fn annotation_string_args(&mut self, sym: SymbolId, full: &str) -> Vec<Option<String>> {
        let Some((file, call)) = call(self, sym, full) else { return Vec::new() };
        let (ast, names) = self.file(file);
        let View::Apply { args, .. } = view(ast, ast.deref(call)) else { return Vec::new() };
        let string = |arg: NodeId| {
            let mut arg = ast.deref(arg);
            if ast.node(arg).tag == NAMEDARG {
                arg = ast.deref(*ast.kids(arg).last()?);
            }
            let node = ast.node(arg);
            (node.tag == STRINGconst).then(|| names.get(node.a as usize).cloned()).flatten()
        };
        args.iter().map(|&arg| string(arg)).collect()
    }

    /// The classes of the annotations on `sym` in its TASTy, in order.
    pub fn tasty_annotations(&mut self, sym: SymbolId) -> Vec<SymbolId> {
        let Some((file, mods)) = mods(self, sym) else { return Vec::new() };
        let types: Vec<NodeId> = annotations(self.file(file).0, &mods).map(|(ty, _)| ty).collect();
        let types: Vec<_> = types.into_iter().map(|ty| self.type_at(file, ty)).collect();
        types.into_iter().filter_map(|t| self.class_symbol(t)).collect()
    }
}
