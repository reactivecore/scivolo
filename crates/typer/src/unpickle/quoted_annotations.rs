//! The annotations of the definitions in quotes read from TASTy.

use super::Unpickler;
use tasty::defn::MACRO_ANNOTATION;
use tasty::tags::ANNOTATION;
use tasty::{NodeId, SymbolId};

impl Unpickler<'_> {
    /// Records the annotation classes of modifiers `mods` on `s`: all on a definition in a pickled
    /// quote; the macro annotations on a local definition and on one in a quote of a file, which
    /// the inlining expands, the latter with its tree. A definition in a quote of a file gets
    /// all its annotation trees for the quote's pickle, else all its classes, which the pickle
    /// refuses without their trees.
    pub fn annotate_quoted(&mut self, s: SymbolId, mods: &[NodeId]) {
        let local = self.u.symbol(s).owner.is_some_and(|o| !self.u.is_class(o));
        let in_quote = self.holes.is_none() && self.level > 0;
        if self.holes.is_none() && !local && !in_quote {
            return;
        }
        let base = self.u.class_ref(MACRO_ANNOTATION);
        let base = self.u.class_symbol(base);
        let annotations: Vec<NodeId> = mods.iter().copied().filter(|&m| self.tag(m) == ANNOTATION).collect();
        let (mut trees, mut classes) = (Some(Vec::new()), Vec::new());
        for m in annotations {
            let tpe = self.ty(self.kids(m)[0]);
            let Some(c) = self.u.class_symbol(tpe) else { continue };
            let is_macro = base.is_some_and(|b| self.u.derives_from(c, b));
            if self.holes.is_some() || is_macro {
                self.u.annotate(s, c);
            }
            if !in_quote {
                continue;
            }
            classes.push(c);
            let tree = self.term(self.kids(m)[1]).ok();
            if is_macro && let Some(tree) = tree {
                self.tpd.annotate(s, tree);
            }
            trees = trees.zip(tree).map(|(mut all, t)| {
                all.push(t);
                all
            });
        }
        match trees {
            Some(trees) if !trees.is_empty() => self.tpd.set_quote_annotations(s, trees),
            Some(_) => {}
            None => classes.into_iter().for_each(|c| self.u.annotate(s, c)),
        }
    }
}
