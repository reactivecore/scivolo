// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
//   compiler/src/dotty/tools/backend/jvm/BCodeIdiomatic.scala
//! String concatenation as `invokedynamic` of `StringConcatFactory.makeConcatWithConstants`
//! (dotty's `genStringConcat`, `liftStringConcat`, `genIndyStringConcat`).

use super::Gen;
use super::body::{Body, Operand};
use super::closures::BOOTSTRAP;
use super::descriptors::{descriptor, method_type};
use classfile::{Constant, Handle, Invoke};
use lower::Result;
use lower::backend::concat::{Concat, is_string_concat, string_concat};
use names::nme;
use syntax::ast::constant::Constant as Literal;
use typer::tpd::{TNodeId, Tree};

/// The most argument slots of one `makeConcatWithConstants` call site.
const MAX_SLOTS: i32 = 200;
/// The recipe's hole for an argument and for a constant.
const TAG_ARG: u16 = 1;
const TAG_CONST: u16 = 2;

impl Gen<'_, '_> {
    /// Whether `t` calls `String.+` or a number's `+` of a `String` (dotty's `CONCAT`).
    pub fn is_concat(&mut self, t: TNodeId) -> bool {
        let Tree::Apply { fun, .. } = *self.l.tpd.tree(t) else { return false };
        self.l.tpd.sym(fun).is_some_and(|m| is_string_concat(self.l, m))
    }

    /// String concatenation `t`.
    pub fn concat(&mut self, b: &mut Body, t: TNodeId) -> Result<i32> {
        let operands = match string_concat(self.l, t) {
            Concat::ValueOf(arg) => {
                self.expr(b, arg)?;
                let d = "(Ljava/lang/Object;)Ljava/lang/String;";
                b.code.invoke(Invoke::Static, b.pool, "java/lang/String", nme::VALUE_OF, d);
                return Ok(1);
            }
            Concat::Operands(operands) => operands,
        };
        let (mut recipe, mut types, mut constants) = (Vec::new(), String::new(), Vec::new());
        let (mut slots, mut concats) = (0, 1);
        for o in operands {
            let desc = descriptor(&lower::erased_type(self.l, o));
            let size = classfile::value_slots(&desc);
            if slots + size >= MAX_SLOTS {
                concat_call(b, &recipe, &types, &constants);
                b.operand(b.code.stack() - 1, 1, Operand::Desc("L"));
                concats += 1;
                slots = 0;
                (recipe, types, constants) = (Vec::new(), String::new(), Vec::new());
            }
            match self.l.tpd.tree(o) {
                Tree::Literal { value: Literal::String(s) }
                    if s.contains(&TAG_ARG) || s.contains(&TAG_CONST) =>
                {
                    slots += size;
                    recipe.push(TAG_CONST);
                    constants.push(s.to_vec());
                }
                Tree::Literal { value: Literal::String(s) } => recipe.extend_from_slice(s),
                _ => {
                    slots += size;
                    recipe.push(TAG_ARG);
                    types.push_str(&desc);
                    self.own_type(b, o, &desc);
                    self.expr(b, o)?;
                }
            }
        }
        concat_call(b, &recipe, &types, &constants);
        if concats > 1 {
            let recipe = vec![TAG_ARG; concats];
            concat_call(b, &recipe, &"Ljava/lang/String;".repeat(concats), &[]);
        }
        Ok(1)
    }
}

/// The call of `makeConcatWithConstants` with `recipe`, arguments of descriptors `types` on the
/// stack, and `constants`.
fn concat_call(b: &mut Body, recipe: &[u16], types: &str, constants: &[Vec<u16>]) {
    let d = format!("({BOOTSTRAP}Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/invoke/CallSite;");
    let bootstrap =
        Handle::static_method("java/lang/invoke/StringConcatFactory", "makeConcatWithConstants", &d);
    let args: Vec<Constant> =
        std::iter::once(recipe).chain(constants.iter().map(Vec::as_slice)).map(Constant::String).collect();
    let desc = method_type(types, "Ljava/lang/String;");
    b.code.invoke_dynamic(b.pool, ("makeConcatWithConstants", &desc), &bootstrap, &args);
}
