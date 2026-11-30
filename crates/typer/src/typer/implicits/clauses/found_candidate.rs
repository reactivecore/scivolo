// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Missing implicit arguments whose one possible candidate lacks its own first argument, which
//! dotty's `MissingImplicitArgument` shows after `I found:`.

use super::super::super::{Typer, errors};
use super::ImplicitClause;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::shown_types::MAX_ONE_LINE;
use tasty::{SymbolId, TypeId, TypeVars};

impl ImplicitClause {
    /// Reports that no implicit supplies parameter `param` of type `formal` where its one
    /// possible candidate, a given or implicit method of an object, takes an implicit argument
    /// first that no implicit supplies, as for `given (using Bar): Foo` and `summon[Foo]`
    /// (`Foo.given_Foo(/* missing */summon[Bar])`), and returns an error tree.
    pub fn candidate_unsupplied(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let s = t.sole_supplier(formal, (self.meth, self.tree), self.ctx)?;
        let path = static_path(t, s)?;
        let mark = t.constraint.mark();
        let found = applied_text(t, s, formal, self.ctx);
        t.constraint.rollback(mark);
        let (args, missing) = found?;
        let applied = format!("{path}{args}");
        if applied.len() > MAX_ONE_LINE {
            return None;
        }
        let place = self.place(t, param)?;
        let headline = self.not_found_text(t, param, formal, &place)?;
        let text = format!(
            "{headline}.\nI found:\n\n    {applied}\n\nBut no implicit values were found that match type {missing}."
        );
        self.reported(t, errors::missing_implicit(text))
    }
}

/// The type arguments and arguments of candidate `s` applied for `formal` as dotty prints them,
/// `[A](/* missing */summon[B], ???)`, and the type `B` of its first implicit parameter, which no
/// implicit of `ctx` supplies; `None` for type arguments `formal` does not determine.
fn applied_text(t: &mut Typer<'_>, s: SymbolId, formal: TypeId, ctx: Ctx) -> Option<(String, String)> {
    let info = t.u.info(s);
    let (vars, info) = match t.u.poly(info).map(|p| (p.binder, p.params.to_vec(), p.result)) {
        Some((binder, params, result)) => {
            let names: Vec<_> = params.iter().map(|&(n, _)| n).collect();
            let vars: Vec<TypeId> = names.iter().map(|_| t.constraint.fresh(t.u)).collect();
            (vars.clone(), t.instantiate_poly(result, binder, &names, &vars, Some(s)))
        }
        None => (Vec::new(), info),
    };
    let m = t.u.method(info).filter(|m| m.implicit)?;
    let (params, result) = (m.param_types(), m.result);
    if params.is_empty() || t.u.method(result).is_some() || !t.conforms(result, formal) {
        return None;
    }
    let mut targs = Vec::new();
    for v in vars {
        let arg = t.zonk(v);
        if !t.is_fully_defined(arg) {
            return None;
        }
        targs.push(t.message_text(arg)?);
    }
    let first = t.zonk(params[0]);
    if !t.unsuppliable_nested(first, ctx) {
        return None;
    }
    let missing = t.message_text(first)?;
    let targs = match targs.is_empty() {
        true => String::new(),
        false => format!("[{}]", targs.join(", ")),
    };
    let rest = ", ???".repeat(params.len() - 1);
    Some((format!("{targs}(/* missing */summon[{missing}]{rest})"), missing))
}

/// The path dotty prints for a reference to `s`, a member of an object nested only in objects
/// of a package: `pkg.Order.orderList`; `None` for another owner or the `scala` package.
fn static_path(t: &mut Typer<'_>, s: SymbolId) -> Option<String> {
    let mut names = vec![t.u.symbol(s).name.clone()];
    let mut owner = t.u.symbol(s).owner?;
    while t.u.is_module_class(owner) {
        let name = t.u.symbol(owner).name.clone();
        if tasty::is_package_object_name(&name) {
            return None;
        }
        names.push(tasty::module_name(&name)?.to_owned());
        owner = t.u.symbol(owner).owner?;
    }
    if names.len() < 2 || t.u.symbol(owner).kind != tasty::Kind::Package {
        return None;
    }
    let package = t.u.full_name(owner);
    if ["scala", "java.lang"].contains(&package.as_str()) {
        return None;
    }
    if owner != t.u.root() && !package.is_empty() && !package.contains('<') {
        names.push(package);
    }
    names.reverse();
    Some(names.join("."))
}
