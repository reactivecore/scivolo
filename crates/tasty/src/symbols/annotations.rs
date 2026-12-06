//! The annotations of symbols: recorded for those defined outside TASTy, read from TASTy for
//! the others.

use super::entries::{annotations, first_int, first_string, names_ref};
use super::{FileId, SymbolId, Universe};
use crate::shared_map::SharedMap;
use crate::tags::NEW;
use crate::{Ast, NodeId, View, view};

/// How many aliases the type of an annotation is followed through for its meta-annotations.
const MAX_META_ALIASES: u32 = 64;

/// The annotations and access qualifiers recorded for the symbols defined outside TASTy; a fork
/// copies them as one value.
#[derive(Clone, Default)]
pub struct Annotations {
    /// The annotation classes of each symbol.
    pub classes: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The string literal that is the only argument of each such annotation, by symbol and class.
    pub strings: SharedMap<(SymbolId, SymbolId), Vec<Option<String>>>,
    /// The symbol the path that is the first argument of each such annotation of a pickle refers
    /// to, by symbol and class.
    pub paths: SharedMap<(SymbolId, SymbolId), SymbolId>,
    /// The `scala.annotation.meta` classes meta-annotating each such annotation, by symbol and
    /// class.
    pub metas: SharedMap<(SymbolId, SymbolId), Vec<SymbolId>>,
    /// The class or package `q` of `private[q]` or `protected[q]` of each symbol.
    pub access_qualifiers: SharedMap<SymbolId, SymbolId>,
}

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

impl Universe {
    /// Records that an annotation of class `class` annotates `sym`, a symbol defined outside TASTy.
    pub fn annotate(&mut self, sym: SymbolId, class: SymbolId) {
        let classes = self.annotations.classes.get_or_insert_with(sym, Vec::new);
        if !classes.contains(&class) {
            classes.push(class);
        }
    }

    /// The annotation classes recorded for `sym`, a symbol defined outside TASTy, in order.
    pub fn annotations(&self, sym: SymbolId) -> &[SymbolId] {
        self.annotations.classes.get(&sym).map_or(&[], Vec::as_slice)
    }

    /// Whether an annotation of the class with full name `full` annotates `sym`.
    pub fn is_annotated(&mut self, sym: SymbolId, full: &str) -> bool {
        if self.symbol(sym).tree.is_none() {
            return self.has_recorded_annotation(sym, full);
        }
        self.annotation_call(sym, full).is_some()
    }

    /// Whether an annotation class recorded for `sym` has full name `full`.
    pub fn has_recorded_annotation(&self, sym: SymbolId, full: &str) -> bool {
        self.annotations(sym).iter().any(|&c| self.full_name(c) == full)
    }

    /// Records one more annotation with arguments of class `class` on `sym`, a symbol defined
    /// outside TASTy, with `arg` if a string literal is its only argument.
    pub fn annotate_string(&mut self, sym: SymbolId, class: SymbolId, arg: Option<String>) {
        self.annotations.strings.get_or_insert_with((sym, class), Vec::new).push(arg);
    }

    /// The string literal arguments recorded for the annotations of class `class` on `sym`, one
    /// per annotation with arguments, in order.
    pub fn annotation_strings(&self, sym: SymbolId, class: SymbolId) -> &[Option<String>] {
        self.annotations.strings.get(&(sym, class)).map_or(&[], Vec::as_slice)
    }

    /// Records meta-annotation class `meta` on an annotation of class `class` on `sym`.
    pub fn annotate_meta(&mut self, sym: SymbolId, class: SymbolId, meta: SymbolId) {
        let metas = self.annotations.metas.get_or_insert_with((sym, class), Vec::new);
        if !metas.contains(&meta) {
            metas.push(meta);
        }
    }

    /// The annotation classes of `sym`, recorded or in its TASTy, meta-annotated
    /// `scala.annotation.meta.<target>` for one of `targets`, where they annotate it or their
    /// class, and if `none_of` is not empty, those meta-annotated for none of `none_of` (dotty's
    /// `annotationsCarrying`).
    pub fn annotations_carrying(
        &mut self,
        sym: SymbolId,
        targets: &[&str],
        none_of: &[&str],
    ) -> Vec<SymbolId> {
        let annotations = match self.symbol(sym).tree {
            Some(_) => self.tasty_annotation_metas(sym),
            None => {
                let recorded = self.annotations(sym).iter();
                recorded
                    .map(|&c| (c, self.annotations.metas.get(&(sym, c)).cloned().unwrap_or_default()))
                    .collect()
            }
        };
        let carried =
            annotations.into_iter().filter(|(c, metas)| self.carries(*c, metas.clone(), targets, none_of));
        carried.map(|(c, _)| c).collect()
    }

    /// Determines whether an annotation of class `class` meta-annotated by the classes `metas` is
    /// meta-annotated `scala.annotation.meta.<target>`, there or on `class`, for one of `targets`,
    /// or if `none_of` is not empty, for none of `none_of` (dotty's `hasOneOfMetaAnnotation`).
    pub fn carries(
        &mut self,
        class: SymbolId,
        mut metas: Vec<SymbolId>,
        targets: &[&str],
        none_of: &[&str],
    ) -> bool {
        metas.extend(self.tasty_annotations(class));
        metas.extend_from_slice(self.annotations(class));
        metas.retain(|&m| self.full_name(m).starts_with("scala.annotation.meta."));
        let carries = |set: &[&str]| metas.iter().any(|&m| set.contains(&self.symbol(m).name.as_str()));
        carries(targets) || !none_of.is_empty() && !carries(none_of)
    }

    /// The first `Int` argument of the annotation of the class with full name `full` on method
    /// `sym` in its TASTy.
    pub fn annotation_int(&mut self, sym: SymbolId, full: &str) -> Option<i32> {
        let (file, call) = self.annotation_call(sym, full)?;
        first_int(self.file(file).0, call)
    }

    /// The first string argument of the annotation of the class with full name `full` on method
    /// `sym` in its TASTy.
    pub fn annotation_string(&mut self, sym: SymbolId, full: &str) -> Option<String> {
        let (file, call) = self.annotation_call(sym, full)?;
        let (ast, names) = self.file(file);
        first_string(ast, names, call)
    }

    /// Records that the first argument of an annotation of class `class` on `sym`, a symbol of a
    /// pickle, is a path referring to `path`.
    pub fn annotate_path(&mut self, sym: SymbolId, class: SymbolId, path: SymbolId) {
        self.annotations.paths.insert((sym, class), path);
    }

    /// The symbol the first argument of the annotation of the class with full name `full` on
    /// `sym`, in its TASTy or recorded from a pickle, refers to, if it is a path such as
    /// `js.Symbol.iterator`.
    pub fn annotation_path_arg(&mut self, sym: SymbolId, full: &str) -> Option<SymbolId> {
        if self.symbol(sym).tree.is_none() {
            let class = self.annotations(sym).iter().copied().find(|&c| self.full_name(c) == full)?;
            return self.annotations.paths.get(&(sym, class)).copied();
        }
        let (file, call) = self.annotation_call(sym, full)?;
        let (ast, _) = self.file(file);
        let View::Apply { args: &[arg, ..], .. } = view(ast, call) else { return None };
        let arg = ast.deref(arg);
        let t = self.type_at(file, arg);
        self.sym_of(t).or_else(|| self.resolve_ref(t))
    }

    /// The first string argument of the annotation of the class with full name `full` on `sym`,
    /// in its TASTy or recorded for a symbol of this run.
    pub fn annotation_literal(&mut self, sym: SymbolId, full: &str) -> Option<String> {
        if self.symbol(sym).tree.is_some() {
            return self.annotation_string(sym, full);
        }
        let class = self.annotations(sym).iter().copied().find(|&c| self.full_name(c) == full)?;
        self.annotation_strings(sym, class).first().cloned().flatten()
    }

    /// Records the annotations on `from`, in its TASTy or recorded, on `to` with their string
    /// arguments and meta-annotations, but those of the class with full name `except`.
    pub fn copy_annotations(&mut self, from: SymbolId, to: SymbolId, except: &str) {
        let classes = match self.symbol(from).tree {
            Some(_) => self.tasty_annotations(from),
            None => self.annotations(from).to_vec(),
        };
        for class in classes {
            if self.full_name(class) != except {
                self.copy_annotation(from, to, class);
            }
        }
    }

    /// Records the annotations of class `class` on `from` on `to` with their string arguments
    /// and meta-annotations.
    pub fn copy_annotation(&mut self, from: SymbolId, to: SymbolId, class: SymbolId) {
        self.annotate(to, class);
        for arg in self.annotation_strings(from, class).to_vec() {
            self.annotate_string(to, class, arg);
        }
        if let Some(metas) = self.annotations.metas.get(&(from, class)).cloned() {
            self.annotations.metas.get_or_insert_with((to, class), Vec::new).extend(metas);
        }
    }

    /// The classes of the annotations on `sym` in its TASTy, in order.
    pub fn tasty_annotations(&mut self, sym: SymbolId) -> Vec<SymbolId> {
        let Some((file, mods)) = self.tasty_mods(sym) else { return Vec::new() };
        let types: Vec<NodeId> = annotations(self.file(file).0, &mods).map(|(ty, _)| ty).collect();
        let types: Vec<_> = types.into_iter().map(|ty| self.type_at(file, ty)).collect();
        types.into_iter().filter_map(|t| self.class_symbol(t)).collect()
    }

    /// The file of the TASTy of definition `sym` and the modifiers of its tree there.
    fn tasty_mods(&mut self, sym: SymbolId) -> Option<(FileId, Vec<NodeId>)> {
        let (file, id) = self.symbol(sym).tree?;
        let (ast, _) = self.file(file);
        let mods = match view(ast, id) {
            View::DefDef { parts, .. } => parts.mods,
            View::ValDef { mods, .. } | View::Param { mods, .. } | View::TypeDef { mods, .. } => mods,
            _ => return None,
        };
        Some((file, mods.to_vec()))
    }

    /// Determines the classes of the annotations on `sym` in its TASTy, in order, each with the
    /// classes of the meta-annotations on the type its `new` creates, also through aliases.
    fn tasty_annotation_metas(&mut self, sym: SymbolId) -> Vec<(SymbolId, Vec<SymbolId>)> {
        let Some((file, mods)) = self.tasty_mods(sym) else { return Vec::new() };
        let ast = self.file(file).0;
        let types: Vec<NodeId> =
            annotations(ast, &mods).map(|(ty, call)| created_type(ast, call).unwrap_or(ty)).collect();
        let mut out = Vec::new();
        for ty in types {
            let (mut t, mut metas) = (self.type_at(file, ty), Vec::new());
            for _ in 0..MAX_META_ALIASES {
                while let Some((inner, meta)) = self.annotated(t) {
                    metas.extend(self.class_symbol(meta));
                    t = inner;
                }
                match self.dealias_step(t) {
                    next if next == t => break,
                    next => t = next,
                }
            }
            out.extend(self.class_symbol(t).map(|c| (c, metas)));
        }
        out
    }

    /// The constructor call of the first annotation of the class with full name `full` on method
    /// or class `sym` in its TASTy.
    fn annotation_call(&mut self, sym: SymbolId, full: &str) -> Option<(FileId, NodeId)> {
        let (file, mods) = self.tasty_mods(sym)?;
        let name = full.rsplit('.').next().unwrap_or(full);
        let (ast, names) = self.file(file);
        let named: Vec<_> =
            annotations(ast, &mods).filter(|&(ty, _)| names_ref(ast, names, ty, name)).collect();
        named.into_iter().find_map(|(ty, call)| {
            let t = self.type_at(file, ty);
            self.is_class_named(t, full).then_some((file, call))
        })
    }
}
