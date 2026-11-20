// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PureStats.scala
//! The statements dotty's `PureStats` drops, and the kinds of constructors.

use super::Gen;
use super::body::Body;
use lower::Result;
use names::nme;
use tasty::SymbolId;
use typer::tpd::TNodeId;

impl Gen<'_, '_> {
    /// Generates statement `t` of a block and drops its value; generates nothing for a pure `t`
    /// but the qualifier of a static selection.
    pub fn block_stat(&mut self, b: &mut Body, t: TNodeId) -> Result<()> {
        match lower::is_pure_statement(self.l, t) {
            true => Ok(()),
            false => self.stat(b, t),
        }
    }

    /// Determines whether `m` is a primary constructor, whose statements are a class body's.
    pub fn is_primary_constructor(&mut self, m: Option<SymbolId>) -> bool {
        let Some(m) = m.filter(|&m| self.l.u.is_constructor(m)) else { return false };
        let Some(class) = self.l.u.symbol(m).owner else { return false };
        self.l.u.decls_named(class, nme::CONSTRUCTOR).first() == Some(&m)
    }

    /// Determines whether `m` is a secondary constructor, whose body ends with a `()` added by
    /// the parser (dotty's `SyntheticUnit`).
    pub fn is_secondary_constructor(&mut self, m: Option<SymbolId>) -> bool {
        m.is_some_and(|m| self.l.u.is_constructor(m)) && !self.is_primary_constructor(m)
    }
}
