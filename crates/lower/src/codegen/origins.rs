//! The class each NIR file of a unit is generated from, and the source of that class.

use super::Gen;
use crate::Result;
use crate::output::NirOrigin;
use nir::{Global, GlobalId};
use tasty::{Kind, SymbolId};
use typer::tpd::TNodeId;

impl Gen<'_, '_> {
    /// Records class `class` as the origin of the NIR file of class `top` it defines.
    pub fn note_origin(&mut self, top: GlobalId, class: SymbolId) {
        self.origins.insert(top, class);
    }

    /// Generates class definition `td`, recorded as the origin of the classes it defines: its
    /// own, its closures' and those reflection instantiates.
    pub fn gen_class_with_origins(&mut self, td: TNodeId) -> Result<()> {
        let from = self.defns.len();
        self.gen_class(td)?;
        self.note_origins(td, from);
        Ok(())
    }

    /// Records the class of definition `td` as the origin of the NIR files of the definitions from
    /// index `from` on: of a class defined there, and of the class of a member, such as the
    /// `VarHandle` field of a lazy value in an object it names, unless one is recorded.
    pub fn note_origins(&mut self, td: TNodeId, from: usize) {
        let Some(class) = self.l.tpd.sym(td) else { return };
        for i in from..self.defns.len() {
            let name = self.defns[i].name;
            match *self.pool.global(name) {
                Global::Top(_) => self.note_origin(name, class),
                Global::Member(top, _) => _ = self.origins.entry(top).or_insert(class),
                _ => {}
            }
        }
    }

    /// Determines the origin of the NIR file of top-level name `top`: its class, and the source of
    /// the top-level class that class is in or was lifted out of, else of its own definition.
    pub fn origin(&self, top: GlobalId) -> Option<NirOrigin> {
        let class = *self.origins.get(&top)?;
        let mut first = class;
        while let Some(o) = self.l.original_owner(first).filter(|&o| self.l.u.symbol(o).kind != Kind::Package)
        {
            first = o;
        }
        let span = self.spans.get(&first).or_else(|| self.spans.get(&class))?;
        Some(NirOrigin { class, source: self.l.sources.index(span.start()) })
    }
}
