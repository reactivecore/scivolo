//! A view on the qualifier of a failed call found for its arguments typed again, where those the
//! failed member kept typed find none.

use super::super::super::Typer;
use super::plain_args::is_retypable_arg;
use super::qualifier::QualifierView;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::NodeId;

impl Typer<'_> {
    /// Finds `qual` converted to have a member `name` that applies to `args`, all arguments of
    /// `proto`, typed again without parameter types, if none defines a member: `1` kept as
    /// `1L` for `def p(x: Long, y: Int)` in `a.p(1, "s")` is an `Int` for a view's
    /// `def p(x: Int, y: String)`. A view found drops the kept arguments, so the viewed call types
    /// them again (docs/upstream-bugs.md, 40).
    pub fn converted_retyped(
        &mut self,
        qual: TNodeId,
        name: &str,
        (proto, args): (usize, &[NodeId]),
        ctx: Ctx,
    ) -> Option<QualifierView> {
        if !args.iter().all(|&a| is_retypable_arg(self.ast, a)) {
            return None;
        }
        let arg_ctx = self.protos[proto].ctx;
        let (types, _, _) = self.forgetting_definitions(args, |t| {
            t.speculatively(|t| {
                let typed: Vec<TNodeId> = args.iter().map(|&a| t.unexpected_arg(a, arg_ctx)).collect();
                typed.into_iter().map(|a| t.zonk(t.tpd.tpe(a))).collect::<Vec<_>>()
            })
        });

        let converted = self.converted_for(qual, name, (proto, true), (&types, false), ctx)?;
        self.drop_kept_args(proto);
        Some(converted)
    }
}
