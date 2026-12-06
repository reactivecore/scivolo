// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The annotations an export forwarder and its parameters take from the member it forwards to
//! (dotty's `addForwarder`).

use crate::typer::Typer;
use tasty::SymbolId;
use tasty::defn::{JS_ANNOTATION_PACKAGE, JS_NATIVE, MACRO_ANNOTATION, TAILREC};

impl Typer<'_> {
    /// Gives export forwarder `fwd` the annotations of `target`, but `@tailrec`, `@main`, macro
    /// annotations and on Scala.js the JS annotations: those of a definition of the unit last written first, those read from
    /// the TASTy of a member of the library in order, none where that read is refused.
    pub fn forward_annotations(&mut self, fwd: SymbolId, target: SymbolId) {
        if self.u.symbol(target).tree.is_some() {
            self.forward_library_annotations(fwd, target);
        } else {
            self.copy_annotations(target, fwd, true);
        }
        if self.u.is_java_defined(target) {
            self.syms.java_forwarders.push((fwd, target));
        }
    }

    /// Gives the export forwarders of members of the Java sources the annotations of their
    /// targets, typed after the forwarders were entered.
    pub fn forward_java_source_annotations(&mut self) {
        for (fwd, target) in std::mem::take(&mut self.syms.java_forwarders) {
            self.copy_annotations(target, fwd, true);
        }
    }

    /// Gives parameter `to` of an export forwarder the annotations of parameter `from` of its
    /// target, a definition of the unit, last written first.
    pub fn forward_param_annotations(&mut self, from: SymbolId, to: SymbolId) {
        self.copy_annotations(from, to, false);
    }

    /// Gives export forwarder `fwd` the annotations it takes of `target`, a member of the
    /// library, read from its TASTy.
    fn forward_library_annotations(&mut self, fwd: SymbolId, target: SymbolId) {
        let read = crate::unpickle::annotations(self.u, &mut self.tpd, self.names, target);
        let mut copied = Vec::new();
        for annot in read.unwrap_or_default() {
            let Some(class) = self.u.class_symbol(self.tpd.tpe(annot)) else { continue };
            if self.is_forwarded_annotation(class) {
                self.tpd.mark_read_from(annot, target);
                self.syms.annotations.entry(fwd).or_default().push(annot);
                self.tpd.annotate(fwd, annot);
                if !copied.contains(&class) {
                    copied.push(class);
                    self.u.copy_annotation(target, fwd, class);
                }
            }
        }
    }

    /// Gives `to` the annotations of `from` in reverse order, of a member only those an export
    /// forwarder takes.
    fn copy_annotations(&mut self, from: SymbolId, to: SymbolId, member: bool) {
        self.copy_annotations_where(from, to, |t, class| !member || t.is_forwarded_annotation(class));
    }

    /// Gives `to` the annotations of `from` of the classes `keep` selects, in reverse order.
    pub fn copy_annotations_where(
        &mut self,
        from: SymbolId,
        to: SymbolId,
        keep: impl Fn(&mut Self, SymbolId) -> bool,
    ) {
        let mut classes = Vec::new();
        let queued: Vec<_> = self.syms.annotation_trees.iter().filter(|a| a.0 == from).copied().collect();
        for (_, annot, ctx) in queued.into_iter().rev() {
            let Some((class, _)) = self.annotation_class(annot, ctx) else { continue };
            if keep(self, class) {
                classes.push(class);
                self.syms.annotation_trees.push((to, annot, ctx));
            }
        }

        let typed = self.syms.annotations.get(&from).cloned().unwrap_or_default();
        for annot in typed.into_iter().rev() {
            let Some(class) = self.u.class_symbol(self.tpd.tpe(annot)) else { continue };
            if keep(self, class) {
                classes.push(class);
                self.syms.annotations.entry(to).or_default().push(annot);
                self.tpd.annotate(to, annot);
            }
        }

        let mut copied = Vec::new();
        for class in classes {
            if !copied.contains(&class) {
                copied.push(class);
                self.u.copy_annotation(from, to, class);
            }
        }
    }

    /// Whether an export forwarder takes an annotation of class `class` from its target; on
    /// Scala.js not `@js.native` and those of `scala.scalajs.js.annotation`, which dotty's
    /// `PrepJSInterop.stripJSAnnotsOnExported` removes before the TASTy is pickled.
    fn is_forwarded_annotation(&mut self, class: SymbolId) -> bool {
        let macro_base = self.u.class_ref(MACRO_ANNOTATION);
        let is_macro = self.u.sym_of(macro_base).is_some_and(|b| self.u.derives_from(class, b));
        let kept =
            self.u.full_name(class) != TAILREC && self.defn.main_annot(self.u) != Ok(class) && !is_macro;
        kept && !(self.u.modes.scala_js && self.is_js_annotation(class))
    }

    /// Whether annotation class `class` is `@js.native` or of `scala.scalajs.js.annotation`.
    fn is_js_annotation(&mut self, class: SymbolId) -> bool {
        let package = self.u.package(JS_ANNOTATION_PACKAGE);
        self.u.full_name(class) == JS_NATIVE || package.is_some() && self.u.symbol(class).owner == package
    }
}
