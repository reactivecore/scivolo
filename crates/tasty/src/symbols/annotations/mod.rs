//! The annotations of symbols: recorded for those defined outside TASTy, read from TASTy for
//! the others.

mod tasty;

use super::{SymbolId, Universe};
use crate::shared_map::SharedMap;
use crate::{View, view};

/// The annotations and access qualifiers recorded for the symbols defined outside TASTy; a fork
/// copies them as one value.
#[derive(Clone, Default)]
pub struct Annotations {
    /// The annotation classes of each symbol.
    pub classes: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The arguments of each such annotation with arguments, by symbol and class, in order: each
    /// one's string if it is a string literal.
    pub strings: SharedMap<(SymbolId, SymbolId), Vec<Vec<Option<String>>>>,
    /// The symbol the path that is the first argument of each such annotation of a pickle refers
    /// to, by symbol and class.
    pub paths: SharedMap<(SymbolId, SymbolId), SymbolId>,
    /// The `scala.annotation.meta` classes meta-annotating each such annotation, by symbol and
    /// class.
    pub metas: SharedMap<(SymbolId, SymbolId), Vec<SymbolId>>,
    /// The class or package `q` of `private[q]` or `protected[q]` of each symbol.
    pub access_qualifiers: SharedMap<SymbolId, SymbolId>,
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
        tasty::call(self, sym, full).is_some()
    }

    /// Whether an annotation class recorded for `sym` has full name `full`.
    pub fn has_recorded_annotation(&self, sym: SymbolId, full: &str) -> bool {
        self.annotations(sym).iter().any(|&c| self.full_name(c) == full)
    }

    /// Records one more annotation of class `class` on `sym`, a symbol defined outside TASTy, with
    /// arguments `args`: each one's string if it is a string literal.
    pub fn annotate_args(&mut self, sym: SymbolId, class: SymbolId, args: Vec<Option<String>>) {
        self.annotations.strings.get_or_insert_with((sym, class), Vec::new).push(args);
    }

    /// The arguments recorded for the annotations of class `class` on `sym`, one list per
    /// annotation with arguments, in order: each one's string if it is a string literal.
    pub fn annotation_args(&self, sym: SymbolId, class: SymbolId) -> &[Vec<Option<String>>] {
        self.annotations.strings.get(&(sym, class)).map_or(&[], Vec::as_slice)
    }

    /// Collects the first argument recorded for each annotation of class `class` on `sym` with
    /// arguments, in order: its string if it is a string literal.
    pub fn annotation_strings(&self, sym: SymbolId, class: SymbolId) -> Vec<Option<String>> {
        self.annotation_args(sym, class).iter().map(|args| args.first().cloned().flatten()).collect()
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
            Some(_) => tasty::metas(self, sym),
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
        let (file, call) = tasty::call(self, sym, full)?;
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

    /// Collects the arguments of the first annotation of the class with full name `full` on
    /// `sym`, in its TASTy or recorded for a symbol of this run: each one's string if it is a
    /// string literal; none without such an annotation or arguments.
    pub fn annotation_literals(&mut self, sym: SymbolId, full: &str) -> Vec<Option<String>> {
        if self.symbol(sym).tree.is_some() {
            return self.annotation_string_args(sym, full);
        }
        let class = self.annotations(sym).iter().copied().find(|&c| self.full_name(c) == full);
        class.and_then(|c| self.annotation_args(sym, c).first().cloned()).unwrap_or_default()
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
        for args in self.annotation_args(from, class).to_vec() {
            self.annotate_args(to, class, args);
        }
        if let Some(metas) = self.annotations.metas.get(&(from, class)).cloned() {
            self.annotations.metas.get_or_insert_with((to, class), Vec::new).extend(metas);
        }
    }
}
