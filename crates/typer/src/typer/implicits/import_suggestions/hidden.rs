// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala

use super::super::super::Typer;
use super::super::candidates::implicit_members;
use super::super::views::root_classes::object_class;
use super::ImportSuggestions;
use crate::ctx::Level;
use tasty::tags::GIVEN;
use tasty::{Kind, SymbolId};

impl ImportSuggestions {
    /// Tells whether a given that may fit is a member of what an import of the context imports
    /// from, but for the root imports: an imported object, or a package object of an imported
    /// package, whose given dotty's message names as not imported with `import given` instead of
    /// suggesting imports (its `hiddenImplicitNote`); `None` if an import is not known yet.
    pub fn hides_suggestions(&self, t: &mut Typer<'_>) -> Option<bool> {
        for c in self.import_sources(t)? {
            for sym in implicit_members(t, c, true) {
                if t.u.symbol(sym).flags.has(GIVEN) && self.may_fit(t, sym) {
                    return Some(true);
                }
            }
        }
        Some(false)
    }

    /// Finds the classes whose members the imports of the context import, the root imports left
    /// out; `None` if an import is not known yet.
    fn import_sources(&self, t: &mut Typer<'_>) -> Option<Vec<SymbolId>> {
        let (mut out, mut level) = (Vec::new(), Some(self.ctx.level));
        while let Some(l) = level {
            if let Level::Import(i) = *t.levels.get(l) {
                let info = t.import_info(i)?;
                let (qual, root_import) = (info.qual, info.expr.is_none());
                let site = t.import_site(qual)?;
                match t.u.symbol(site).kind {
                    _ if root_import => {}
                    Kind::Package => out.extend(t.u.package_objects(site).ok()?),
                    _ if t.u.is_module_class(site) => out.push(site),
                    _ => out.push(object_class(t.u, site)?),
                }
            }
            level = t.levels.outer(l);
        }
        Some(out)
    }
}
