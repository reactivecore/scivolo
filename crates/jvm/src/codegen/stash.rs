// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeSyncAndTry.scala
//! The stack stored in locals around a `try` with handlers, as a handler starts on an empty one.

use super::body::{Body, Operand};
use super::descriptors::{NOTHING, descriptor};
use super::{Gen, unsupported};
use lower::Result;
use syntax::ast::Span;
use tasty::Erased;
use typer::tpd::TNodeId;

/// The stashed values: their descriptors and slots, bottom first, the stack depth and their record.
pub struct Stash {
    depth: i32,
    locals: Vec<(String, u16)>,
    operands: Vec<(i32, i32, Operand)>,
}

impl Gen<'_, '_> {
    /// Stores the values on the stack into new locals, top first; none in dead code, as after the
    /// first argument of `f(???, try x catch …)`. A value of type `Nothing` of two slots, only in
    /// dead code, counts as a `Long`, one of type `Unit` is a `BoxedUnit`.
    pub fn stash(&mut self, b: &mut Body, at: Span) -> Result<Stash> {
        let depth = b.code.stack();
        if !b.code.live() {
            b.code.set_stack(0);
            return Ok(Stash { depth, locals: Vec::new(), operands: std::mem::take(&mut b.operands) });
        }
        let Some(operands) = b.known_operands() else {
            return unsupported(at, "a `try` with handlers where values of unknown types are on the stack");
        };
        let mut locals = Vec::new();
        for (slots, o) in operands {
            let desc = match o {
                Operand::Of(t) => match self.operand_descriptor(t) {
                    d if d == NOTHING && slots == 2 => "J".to_owned(),
                    d if d == "V" => "L".to_owned(),
                    d => d,
                },
                Operand::Desc(d) => d.to_owned(),
            };
            if classfile::value_slots(&desc) != slots {
                return unsupported(
                    at,
                    "a `try` with handlers where values of unknown types are on the stack",
                );
            }
            let slot = b.temp(&desc);
            locals.push((desc, slot));
        }
        for (desc, slot) in locals.iter().rev() {
            b.code.store(desc, *slot);
        }
        Ok(Stash { depth, locals, operands: std::mem::take(&mut b.operands) })
    }

    /// Determines the descriptor of `t`'s value as erasure leaves it: `Object` for the `is.head` of
    /// a `List[Int]`, the underlying type of a value class that is not boxed.
    fn operand_descriptor(&mut self, t: TNodeId) -> String {
        match lower::erased_type(self.l, t) {
            Erased::Value(_, underlying) => descriptor(&underlying),
            e => descriptor(&e),
        }
    }
}

/// Loads the values of `s` back under the `try`'s value of descriptor `desc`, held in `tmp`
/// meanwhile, and clears the references left in locals.
pub fn unstash(b: &mut Body, s: Stash, desc: &str, tmp: Option<u16>) {
    let slots = classfile::value_slots(desc);
    if b.code.live() {
        let result = (slots > 0).then(|| tmp.unwrap_or_else(|| b.temp(desc)));
        if let Some(r) = result {
            b.code.store(desc, r);
        }
        for (d, slot) in &s.locals {
            b.code.load(d, *slot);
            clear_ref(b, d, *slot);
        }
        if let Some(r) = result {
            b.code.load(desc, r);
            clear_ref(b, desc, r);
        }
    }
    b.code.set_stack(s.depth + slots);
    b.operands = s.operands;
}

fn clear_ref(b: &mut Body, desc: &str, slot: u16) {
    if classfile::Kind::of(desc) == classfile::Kind::Reference {
        b.code.aconst_null();
        b.code.store(desc, slot);
    }
}
