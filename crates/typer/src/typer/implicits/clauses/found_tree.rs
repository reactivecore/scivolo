// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/printing/Texts.scala
//! The candidate tree dotty's `MissingImplicitArgument` shows after `I found:`, as its printer
//! lays it out, and the `NotGiven` arguments it shows missing.

use super::super::super::Typer;
use super::super::not_given::{self, not_given_arg};
use super::ImplicitClause;
use crate::ctx::Ctx;
use crate::typer::shown_types::MAX_ONE_LINE;
use syntax::ast::Span;
use tasty::TypeId;

/// dotty's page width, in which its printer lays out a tree.
const PAGE_WIDTH: usize = 80;
/// The indentation of the lines of the tree after `I found:`: the message's 4 and the printer's 2.
const WRAPPED_INDENT: &str = "      ";

impl ImplicitClause {
    /// Determines the `implicitNotFound` text without arguments dotty reports for parameter
    /// `param` of type `formal`, of the parameter or else of the type; `None` for none.
    pub fn custom_text(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        self.not_found_text_shown(t, (param, ""), formal, |_| None)
    }
}

/// Lays out candidate `path` applied to `args` as dotty's printer does (`Text.layout`): on one
/// line where it surely fits; where it surely does not and `args` is one missing argument, after
/// type arguments if any, the argument on the next line, as `p.Scope.given[A](` and
/// `/* missing */summon[X])`; `None` otherwise.
pub fn laid_out(path: &str, args: &str) -> Option<String> {
    let line = format!("{path}{args}");
    if line.len() <= MAX_ONE_LINE {
        return Some(line);
    }
    let (targs, arg) = args.split_at(args.find("(/* missing */")? + 1);
    if arg.contains(", ") {
        return None;
    }
    let head = format!("{path}{targs}");
    let wrapped = line.len() > PAGE_WIDTH && head.len() <= MAX_ONE_LINE && arg.len() + 2 <= MAX_ONE_LINE;
    wrapped.then(|| format!("{head}\n{WRAPPED_INDENT}{arg}"))
}

/// Whether `formal` is `NotGiven[X]` with `X` fully defined and an implicit of `ctx` supplies an
/// `X` at `at`.
pub fn negated_given_exists(t: &mut Typer<'_>, formal: TypeId, at: Option<Span>, ctx: Ctx) -> bool {
    let Some(at) = at else { return false };
    let Some(negated) = not_given_arg(&mut t.types(), formal) else { return false };
    t.is_fully_defined(negated) && not_given::negation_exists(t, negated, at, ctx, 1) == Ok(true)
}
