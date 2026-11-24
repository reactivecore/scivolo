// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The IR calls of Scala methods (dotty's `genApplyMethod`, `genApplyMethodStatically`,
//! `genApplyStatic`).

use super::Gen;
use lower::Result;
use sjsir::{ApplyFlags, Position, Tree, TreeKind, Type};
use tasty::SymbolId;
use tasty::tags::PRIVATE;

impl Gen<'_, '_> {
    /// Calls method `m` of `receiver` dynamically (dotty's `genApplyMethod`).
    pub fn apply_method(
        &mut self,
        receiver: Tree,
        m: SymbolId,
        args: Vec<Tree>,
        pos: &Position,
    ) -> Result<Tree> {
        let method = self.method_ident(m, pos)?;
        let tpe = self.result_type(m)?;
        let kind =
            TreeKind::Apply { flags: ApplyFlags::default(), receiver: Box::new(receiver), method, args, tpe };
        Ok(Tree::new(kind, pos.clone()))
    }

    /// Calls method `m` of `receiver` statically (dotty's `genApplyMethodStatically`).
    pub fn apply_method_statically(
        &mut self,
        receiver: Tree,
        m: SymbolId,
        args: Vec<Tree>,
        pos: &Position,
    ) -> Result<Tree> {
        let mut flags = ApplyFlags::default();
        if self.is_class_constructor(m) {
            flags = flags.with_constructor();
        } else if self.l.u.symbol(m).flags.has(PRIVATE) {
            flags = flags.with_private();
        }
        let owner = self.l.u.symbol(m).owner.expect("a method's class");
        let class_name = self.class_name(owner)?;
        let method = self.method_ident(m, pos)?;
        let tpe = self.result_type(m)?;
        let receiver = Box::new(receiver);
        Ok(Tree::new(
            TreeKind::ApplyStatically { flags, receiver, class_name, method, args, tpe },
            pos.clone(),
        ))
    }

    /// Calls static method `m` (dotty's `genApplyStatic`).
    pub fn apply_static(&mut self, m: SymbolId, args: Vec<Tree>, pos: &Position) -> Result<Tree> {
        let mut flags = ApplyFlags::default();
        if self.l.u.symbol(m).flags.has(PRIVATE) {
            flags = flags.with_private();
        }
        let owner = self.l.u.symbol(m).owner.expect("a method's class");
        let class_name = self.class_name(owner)?;
        let method = self.method_ident(m, pos)?;
        let tpe = self.result_type(m)?;
        Ok(Tree::new(TreeKind::ApplyStatic { flags, class_name, method, args, tpe }, pos.clone()))
    }

    /// Converts the result type of method `m` to an IR type, `void` for a constructor.
    fn result_type(&mut self, m: SymbolId) -> Result<Type> {
        match self.l.u.is_constructor(m) {
            true => Ok(Type::Void),
            false => {
                let result = self.l.u.erased_method(m).1;
                self.ir_type(&result)
            }
        }
    }
}
