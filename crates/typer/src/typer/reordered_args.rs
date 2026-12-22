// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Arguments aligned with the parameters by their names (dotty's `Application.reorder`).

use super::{Refusal, Typer};
use crate::tpd::TNodeId;
use rustc_hash::FxHashMap;
use syntax::ast::{NodeId, Tree};
use tasty::{NameId, TypeId};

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

    /// `args` aligned with `params`, the non-repeated parameters, if some are named or parameters
    /// are left to defaults, `None` if they are positional and as many as the parameters take;
    /// those of a method with a parameter named `repeated` also where each named one is at its
    /// parameter's position, as `f(a = 1, xs = 2, 3)`. The elements of the repeated parameter
    /// follow the parameters' slots, as for `f(xs = 2, a = 1)`.
    pub fn aligned_args(
        &self,
        args: &[NodeId],
        params: &[(NameId, TypeId)],
        repeated: Option<NameId>,
    ) -> Result<Option<Aligned>, Misaligned> {
        let named = args.iter().any(|&a| self.arg_name(a).is_some());
        let fits = if repeated.is_some() { args.len() >= params.len() } else { args.len() == params.len() };
        let names: Vec<String> =
            params.iter().map(|&(n, _)| n).chain(repeated).map(|n| self.u.name(n).to_owned()).collect();
        let in_place = (args.iter().enumerate())
            .all(|(i, &a)| self.arg_name(a).is_none_or(|n| names.get(i).is_some_and(|p| *p == n)));
        if fits && (!named || repeated.is_some() && in_place) {
            return Ok(None);
        }
        if repeated.is_none() && !named && args.len() > params.len() {
            return Err(super::report::WRONG_ARITY.into());
        }
        let mut aligned = self.ordered_args(args, &names, repeated.is_some())?;
        if repeated.is_some() && aligned.len() == params.len() + 1 && aligned[params.len()].is_none() {
            aligned.pop();
        }
        if aligned.iter().skip(params.len()).any(Option::is_none) {
            return Err(Refusal::gap("missing element of a repeated parameter").into());
        }
        Ok(Some(aligned))
    }

    /// `args` aligned with the parameters `names` (dotty's `reorder`), as many as there are
    /// parameters, more if the last is `repeated`.
    pub fn ordered_args(
        &self,
        args: &[NodeId],
        names: &[String],
        repeated: bool,
    ) -> Result<Aligned, Misaligned> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < args.len() {
            match self.arg_name(args[i]) {
                Some(n) if names.get(out.len()) == Some(&n) => out.push(Some(args[i])),
                Some(_) => break,
                None => out.push(Some(args[i])),
            }
            i += 1;
        }
        if i < args.len() {
            let named: FxHashMap<String, NodeId> =
                args[i..].iter().filter_map(|&a| self.arg_name(a).map(|n| (n, a))).collect();
            self.handle_named(&names[out.len().min(names.len())..], &args[i..], named, &mut out)?;
        }
        if out.len() > names.len() && !repeated {
            return Err(Refusal::gap("too many arguments").into());
        }
        if out.len() < names.len() {
            out.resize(names.len(), None);
        }
        Ok(out)
    }

    /// dotty's `handleNamed`: the arguments from the first named one on.
    fn handle_named(
        &self,
        mut pnames: &[String],
        mut args: &[NodeId],
        mut named: FxHashMap<String, NodeId>,
        out: &mut Aligned,
    ) -> Result<(), Misaligned> {
        let mut dropped: Vec<String> = Vec::new();
        let mut missing = false;
        loop {
            if let Some(p) = pnames.first()
                && let Some(a) = named.remove(p)
            {
                out.push(Some(a));
                dropped.push(p.clone());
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

    /// Reports named argument `arg` of call `call` of `f`, whose parameters are `params`, that no
    /// parameter left takes (dotty's `handleNamed`): `method m in class Lone: (x: Int): String does
    /// not have a parameter q`, or `parameter x of ... is already instantiated` where a parameter
    /// has its name, as `m(1, x = 2)`; the call's error tree. `typeCheckErrors` does not list it,
    /// where dotty also lists the missing argument of the parameter.
    pub fn unmatched_named_arg(
        &mut self,
        (call, arg): (NodeId, NodeId),
        f: TNodeId,
        params: &[NameId],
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
        let text = match params.iter().any(|&p| self.u.name(p) == name) {
            true => format!("parameter {name} of {shown} is already instantiated"),
            false => format!("{shown} does not have a parameter {name}"),
        };
        self.unlisted_messages();
        self.error(arg, text);
        self.error_tree(self.ast.span(call))
    }
}
