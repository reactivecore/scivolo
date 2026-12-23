// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Arguments aligned with the parameters by their names (dotty's `Application.reorder`).

use super::{Refusal, Typer};
use crate::namer::deprecated_names::ParamNames;
use crate::tpd::TNodeId;
use rustc_hash::FxHashMap;
use syntax::ast::{NodeId, Tree};

/// The arguments of a call aligned with the parameters, `None` where one gets none.
pub type Aligned = Vec<Option<NodeId>>;

/// The refusal of a named argument no parameter takes where a view of the call's qualifier may.
pub const UNMATCHED_VIEWED: &str = "named argument without a parameter, beside a view of the qualifier";

/// Why the arguments of a call do not align with its parameters.
pub enum Misaligned {
    /// A construct outside the subset, or an error reported where the refusal ends typing.
    Refused(Refusal),
    /// A named argument that no parameter left takes, as `q = 3` of `m(q = 3)` for `def m(x: Int)`.
    Unmatched(NodeId),
}

impl From<Refusal> for Misaligned {
    fn from(r: Refusal) -> Self {
        Misaligned::Refused(r)
    }
}

impl Typer<'_> {
    /// The name of argument `a` if it is named.
    pub fn arg_name(&self, a: NodeId) -> Option<String> {
        match *self.ast.tree(a) {
            Tree::NamedArg { name, .. } => Some(self.text(name.name).to_owned()),
            _ => None,
        }
    }

    /// `args` aligned with the parameters `names`, the last one repeated if `repeated`, if some
    /// are named or parameters are left to defaults, `None` if they are positional and as many as
    /// the parameters take; those of a method with a repeated parameter also where each named one
    /// is at its parameter's position, as `f(a = 1, xs = 2, 3)`. The elements of the repeated
    /// parameter follow the parameters' slots, as for `f(xs = 2, a = 1)`.
    pub fn aligned_args(
        &self,
        args: &[NodeId],
        names: &ParamNames,
        repeated: bool,
    ) -> Result<Option<Aligned>, Misaligned> {
        let fixed = names.names.len() - usize::from(repeated);
        let named = args.iter().any(|&a| self.arg_name(a).is_some());
        let fits = if repeated { args.len() >= fixed } else { args.len() == fixed };
        let in_place = (args.iter().enumerate()).all(|(i, &a)| {
            self.arg_name(a).is_none_or(|n| names.names.get(i).is_some_and(|p| names.is_matched_by(p, &n)))
        });
        if fits && (!named || repeated && in_place) {
            return Ok(None);
        }
        if !repeated && !named && args.len() > fixed {
            return Err(super::report::WRONG_ARITY.into());
        }
        let mut aligned = self.ordered_args(args, names, repeated)?;
        if repeated && aligned.len() == fixed + 1 && aligned[fixed].is_none() {
            aligned.pop();
        }
        if aligned.iter().skip(fixed).any(Option::is_none) {
            return Err(Refusal::gap("missing element of a repeated parameter").into());
        }
        Ok(Some(aligned))
    }

    /// `args` aligned with the parameters `names` (dotty's `reorder`), as many as there are
    /// parameters, more if the last is `repeated`.
    pub fn ordered_args(
        &self,
        args: &[NodeId],
        names: &ParamNames,
        repeated: bool,
    ) -> Result<Aligned, Misaligned> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < args.len() {
            match self.arg_name(args[i]) {
                Some(n) if names.names.get(out.len()).is_some_and(|p| names.is_matched_by(p, &n)) => {
                    out.push(Some(args[i]))
                }
                Some(_) => break,
                None => out.push(Some(args[i])),
            }
            i += 1;
        }
        let count = names.names.len();
        if i < args.len() {
            let named: FxHashMap<String, NodeId> =
                args[i..].iter().filter_map(|&a| self.arg_name(a).map(|n| (n, a))).collect();
            let pnames = &names.names[out.len().min(count)..];
            self.handle_named((pnames, names), &args[i..], named, &mut out)?;
        }
        if out.len() > count && !repeated {
            return Err(Refusal::gap("too many arguments").into());
        }
        if out.len() < count {
            out.resize(count, None);
        }
        Ok(out)
    }

    /// dotty's `handleNamed`: the arguments from the first named one on, for the parameters
    /// `pnames` left of `names`.
    fn handle_named(
        &self,
        (mut pnames, names): (&[String], &ParamNames),
        mut args: &[NodeId],
        mut named: FxHashMap<String, NodeId>,
        out: &mut Aligned,
    ) -> Result<(), Misaligned> {
        let mut dropped: Vec<String> = Vec::new();
        let mut missing = false;
        loop {
            let picked = pnames.first().and_then(|p| {
                let usage = [Some(p.as_str()), names.alternative(p)].into_iter().flatten();
                usage.into_iter().find_map(|n| Some((n.to_owned(), named.remove(n)?)))
            });
            if let Some((usage, a)) = picked {
                out.push(Some(a));
                dropped.push(usage);
                pnames = &pnames[1..];
                continue;
            }
            let Some((&a, rest)) = args.split_first() else {
                if pnames.is_empty() {
                    return Ok(());
                }
                pnames = &pnames[1..];
                continue;
            };
            match self.arg_name(a) {
                Some(n) if dropped.contains(&n) => {
                    dropped.retain(|d| *d != n);
                    args = rest;
                }
                Some(n) if !pnames.is_empty() && named.contains_key(&n) => {
                    out.push(None);
                    pnames = &pnames[1..];
                    missing = true;
                }
                Some(_) => return Err(Misaligned::Unmatched(a)),
                None if !dropped.is_empty() || missing => {
                    return Err(Refusal::gap("positional after named argument").into());
                }
                None => {
                    out.push(Some(a));
                    pnames = pnames.get(1..).unwrap_or(&[]);
                    args = rest;
                }
            }
        }
    }

    /// Reports named argument `arg` of call `call` of `f`, whose parameters are `names`, that no
    /// parameter left takes (dotty's `handleNamed`): `method m in class Lone: (x: Int): String does
    /// not have a parameter q`, or `parameter x of ... is already instantiated` where a parameter
    /// has its name, as `m(1, x = 2)`; the call's error tree. `typeCheckErrors` does not list it,
    /// where dotty also lists the missing argument of the parameter.
    pub fn unmatched_named_arg(
        &mut self,
        (call, arg): (NodeId, NodeId),
        f: TNodeId,
        names: &ParamNames,
    ) -> TNodeId {
        let name = self.arg_name(arg).unwrap_or_default();
        let meth = self.tpd.sym(self.tpd.meth_part(f));
        let located = meth.map_or_else(|| "method".to_owned(), |m| self.shown_located(m));
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let info = self.zonk(info);
        let shown = match super::overloads::method_text(self, info) {
            Some(info) => format!("{located}: {info}"),
            None => located,
        };
        let text = match names.names.iter().any(|p| names.is_matched_by(p, &name)) {
            true => format!("parameter {name} of {shown} is already instantiated"),
            false => format!("{shown} does not have a parameter {name}"),
        };
        self.error(arg, text);
        self.unlisted_messages();
        self.error_tree(self.ast.span(call))
    }

    /// Warns of each named argument of `args` that picks its parameter of `names` by a deprecated
    /// name, or that names a parameter whose naming is deprecated, as `f(old = 1)` for
    /// `def f(@deprecatedName("old") neu: Int)`; `aligned` places the arguments, positionally
    /// where `None` (dotty's `checkDeprecationOf` in `reorder`).
    pub fn check_deprecated_arg_names(
        &mut self,
        args: &[NodeId],
        aligned: Option<&Aligned>,
        names: &ParamNames,
    ) {
        for (i, &a) in args.iter().enumerate() {
            let Some(usage) = self.arg_name(a) else { continue };
            let slot = aligned.map_or(Some(i), |slots| slots.iter().position(|&s| s == Some(a)));
            if let Some(p) = slot.and_then(|s| names.names.get(s)) {
                self.check_deprecation_of(names, (p, &usage), self.ast.span(a));
            }
        }
    }
}
