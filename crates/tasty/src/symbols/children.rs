// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The children of sealed classes: the library's from their `@Child` annotations, those of the
//! sources as the typer records them.

use super::entries::annotations;
use super::{SymbolId, Universe};
use crate::shared_map::{SharedMap, SharedSet};
use crate::tags::{APPLY, TYPEAPPLY};
use crate::types::{Decoder, TypeId};
use crate::{Ast, NodeId, View, view};

/// What the typer recorded of the children of the sealed classes defined in source.
#[derive(Clone, Default)]
pub struct SourceChildren {
    /// The children of each sealed class.
    of: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The sealed classes whose children a disjointness proof or a sum mirror used (dotty's
    /// `ChildrenQueried`).
    queried: SharedSet<SymbolId>,
}

impl Universe {
    /// The types the `@Child` annotations of class `c` in its TASTy name, in the order of the
    /// children's definitions (dotty's `children`); `None` for a class without TASTy.
    pub fn decoded_children(&mut self, c: SymbolId) -> Option<Vec<TypeId>> {
        let (file, id) = self.symbol(c).tree?;
        let jdk = self.is_jdk_file(file);
        let Universe { files, by_tree, packages, types, .. } = self;
        let loaded = super::loaded::get(files, file).decoded();
        let ast = &loaded.ast;
        let View::TypeDef { mods, .. } = view(ast, id) else { return None };
        let mut d = Decoder::new((file, ast, &loaded.names), by_tree, packages, types).with_package_this(jdk);
        let annotated: Vec<(TypeId, Option<TypeId>)> = annotations(ast, mods)
            .map(|(ty, call)| (d.ty(ty), type_arg(ast, call).map(|a| d.ty(a))))
            .collect();
        let mut children = Vec::new();
        for (class, arg) in annotated {
            if let Some(arg) = arg
                && self.is_class_named(class, super::defn::CHILD)
            {
                children.push(arg);
            }
        }
        children.reverse();
        Some(children)
    }

    /// Records the children of sealed class `c` defined in source: classes, objects by their
    /// values, enum cases, `c` itself for an anonymous or local child (dotty's `Child` annotations).
    pub fn set_source_children(&mut self, c: SymbolId, children: Vec<SymbolId>) {
        self.source_children.of.insert(c, children);
    }

    /// Adds `child`, found after the children of source class `c` were recorded, to them, `c`
    /// itself only once; `Some(true)` if a disjointness proof or a sum mirror used them (dotty's
    /// `ChildrenQueried`), `None` if none were recorded.
    pub fn add_source_child(&mut self, c: SymbolId, child: SymbolId) -> Option<bool> {
        let children = self.source_children.of.get_mut(&c)?;
        if !children.contains(&child) {
            children.push(child);
        }
        Some(child != c && self.source_children.queried.contains(&c))
    }

    /// Tells whether the children of class `c` are known: recorded if it is defined in source,
    /// else in its TASTy.
    pub fn knows_children(&self, c: SymbolId) -> bool {
        self.source_children.of.contains_key(&c) || self.symbol(c).tree.is_some()
    }

    /// Lists the children of sealed class `c`, from its TASTy or as the typer recorded them, as
    /// symbols: classes, objects' and enum cases' values, `c` itself for an anonymous child; marks
    /// them used. `None` if they are unknown.
    pub fn queried_children(&mut self, c: SymbolId) -> Option<Vec<SymbolId>> {
        if let Some(children) = self.source_children.of.get(&c).cloned() {
            self.source_children.queried.insert(c);
            return Some(children);
        }
        let types = self.decoded_children(c)?;
        types.into_iter().map(|t| self.sym_of(t).or_else(|| self.resolve_ref(t))).collect()
    }

    /// Counts a unit the typer typed into the universe.
    pub fn note_typed_unit(&mut self) {
        self.typed_units += 1;
    }

    /// Tells how many units the typer typed into the universe before, as earlier lines of a repl.
    pub fn typed_units(&self) -> u32 {
        self.typed_units
    }
}

/// The first type argument of the constructor call at `id`, `@Child[C]()`.
fn type_arg(ast: &Ast, id: NodeId) -> Option<NodeId> {
    let id = ast.deref(id);
    match (ast.tag(id), ast.kids(id)) {
        (TYPEAPPLY, [_, arg, ..]) => Some(*arg),
        (APPLY | TYPEAPPLY, [fun, ..]) => type_arg(ast, *fun),
        _ => None,
    }
}
