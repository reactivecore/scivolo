// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Missing implicit arguments whose one possible candidate lacks an argument of its own, which
//! dotty's `MissingImplicitArgument` shows after `I found:`.

use super::super::super::Typer;
use super::ImplicitClause;
use super::failed_expansions::unexpanded_candidate;
use super::found_args::{ArgSite, FailedTree, failed_candidate};
use super::missing_given::candidate_shown;
use crate::ctx::Ctx;
use tasty::tags::HASDEFAULT;
use tasty::{SymbolId, TypeId, TypeVars};

impl ImplicitClause {
    /// Words that no implicit supplies parameter `param` of type `formal` where its one possible
    /// candidate `s`, a given or implicit method of an object, takes an implicit argument that
    /// no implicit supplies, also through its own candidates (`failed_candidate`), as for
    /// `given (using Bar): Foo` and `summon[Foo]` (`Foo.given_Foo(/* missing */summon[Bar])`).
    pub fn candidate_unsupplied(
        &self,
        t: &mut Typer<'_>,
        param: &str,
        formal: TypeId,
        s: SymbolId,
    ) -> Option<String> {
        let failed = self.failed_tree(t, s, formal)?;
        let headline = match self.place(t, param) {
            Some(place) => self.not_found_text(t, param, formal, &place)?,
            None => self.custom_text(t, param, formal)?,
        };
        Some(format!("{headline}.\nI found:\n\n    {}\n\nBut {}.", failed.shown(), failed.reason))
    }

    /// Candidate `s` of the search for `formal` applied to its implicit arguments, one of which
    /// fails (`failed_candidate`), or whose inline expansion failed.
    pub fn failed_tree(&self, t: &mut Typer<'_>, s: SymbolId, formal: TypeId) -> Option<FailedTree> {
        let path = candidate_path(t, s, formal, self.ctx)?;
        if let Some(failed) = unexpanded_candidate(t, &path, (s, formal)) {
            return Some(failed);
        }
        let site = ArgSite { ctx: self.ctx, at: self.at, negation_at: Some(self.at) };
        failed_candidate(t, &path, (s, formal), site, 0)
    }

    /// The one implicit the search for `formal` sees that may supply it, where no implicit of the
    /// context may be converted to it and no import suggestion names one.
    pub fn one_candidate(&self, t: &mut Typer<'_>, formal: TypeId) -> Option<SymbolId> {
        let s = t.suppliers_of(formal, self.ctx)?;
        match (&s.found[..], &s.bounded[..]) {
            (&[(c, true)], []) if !s.convertible && !s.suggested => Some(c),
            _ => None,
        }
    }

    /// Words that no implicit supplies parameter `param` of type `formal` where its one possible
    /// candidate `s`, a polymorphic given or implicit value of an object, fits `formal` only with
    /// a type argument outside its bounds, as `materialize[T <: js.Any]: ConstructorTag[T]` for
    /// `ConstructorTag[ScalaClass]` (dotty's `MismatchedImplicit`).
    pub fn candidate_mismatched(
        &self,
        t: &mut Typer<'_>,
        param: &str,
        formal: TypeId,
        s: SymbolId,
    ) -> Option<String> {
        let path = candidate_path(t, s, formal, self.ctx)?;
        let mark = t.constraint.mark();
        let tparams = out_of_bounds(t, s, formal);
        t.constraint.rollback(mark);
        let tparams = tparams?;
        let candidate = candidate_shown(t, s)?;
        let place = self.place(t, param)?;
        let headline = self.not_found_text(t, param, formal, &place)?;
        let shown = t.message_text(formal)?;
        Some(format!(
            "{headline}.\nI found:\n\n    {path}[{tparams}]\n\nBut {candidate} does not match type {shown}."
        ))
    }
}

/// The type parameters of candidate `s`, a polymorphic value, joined by `, ` where its result
/// conforms to `formal` only with the instance of one of them outside its bounds; `None` otherwise
/// and where one has a lower bound, which dotty shows instead of the parameter.
pub fn out_of_bounds(t: &mut Typer<'_>, s: SymbolId, formal: TypeId) -> Option<String> {
    let info = t.u.info(s);
    let (binder, params, result) = t.u.poly(info).map(|p| (p.binder, p.params.to_vec(), p.result))?;
    if t.u.method(result).is_some() {
        return None;
    }
    let names: Vec<_> = params.iter().map(|&(n, _)| n).collect();
    let vars: Vec<TypeId> = names.iter().map(|_| t.constraint.fresh(t.u)).collect();
    let result = t.instantiate_poly(result, binder, &names, &vars, Some(s));
    if !t.conforms(result, formal) {
        return None;
    }

    let mut violated = false;
    for (&v, &(_, bounds)) in vars.iter().zip(&params) {
        let arg = t.zonk(v);
        if !t.is_fully_defined(arg) {
            return None;
        }
        let bounds = t.instantiate_poly(bounds, binder, &names, &vars, Some(s));
        let (lo, hi) = t.u.bounds(bounds)?;
        let (lo, hi) = (t.zonk(lo), t.zonk(hi));
        if !t.u.is_nothing_ref(lo) {
            return None;
        }
        violated |= !t.u.is_subtype(arg, hi) || !t.u.is_subtype(lo, arg);
    }
    let shown: Vec<String> = names.iter().map(|&n| t.u.name(n).to_owned()).collect();
    violated.then(|| shown.join(", "))
}

/// A candidate with one implicit clause applied for a type.
pub struct AppliedCandidate {
    /// The candidate's type arguments, fully defined.
    pub targs: Vec<TypeId>,
    /// The type of its first implicit parameter.
    pub first: TypeId,
    /// The types of its other implicit parameters, as declared with the type arguments.
    pub rest: Vec<TypeId>,
}

impl Typer<'_> {
    /// Applies candidate `s`, a given or implicit method with one implicit clause and no default
    /// arguments, to the type arguments for which its result conforms to `formal`, as
    /// `given [T](using Show[T]): Show[List[T]]` for `Show[List[Foo]]` takes a `Show[Foo]`;
    /// `None` for another candidate and for type arguments `formal` does not determine. The
    /// constraint keeps the instances of the type arguments.
    pub fn applied_candidate(&mut self, s: SymbolId, formal: TypeId) -> Option<AppliedCandidate> {
        if self.u.symbol(s).decls.iter().any(|&p| self.u.symbol(p).flags.has(HASDEFAULT)) {
            return None;
        }
        let info = self.u.info(s);
        let (vars, info) = match self.u.poly(info).map(|p| (p.binder, p.params.to_vec(), p.result)) {
            Some((binder, params, result)) => {
                let names: Vec<_> = params.iter().map(|&(n, _)| n).collect();
                let vars: Vec<TypeId> = names.iter().map(|_| self.constraint.fresh(self.u)).collect();
                (vars.clone(), self.instantiate_poly(result, binder, &names, &vars, Some(s)))
            }
            None => (Vec::new(), info),
        };
        let m = self.u.method(info).filter(|m| m.implicit)?;
        let (params, result) = (m.param_types(), m.result);
        if params.is_empty() || self.u.method(result).is_some() || !self.conforms(result, formal) {
            return None;
        }

        let targs = vars.into_iter().map(|v| self.zonk(v)).collect::<Vec<_>>();
        if !targs.iter().all(|&a| self.is_fully_defined(a)) {
            return None;
        }
        let first = self.zonk(params[0]);
        Some(AppliedCandidate { targs, first, rest: params[1..].to_vec() })
    }
}

/// The path dotty prints for a reference to `s`, a member of an object nested only in objects
/// of a package: `pkg.Order.orderList`; `None` for another owner or the `scala` package.
pub fn static_path(t: &mut Typer<'_>, s: SymbolId) -> Option<String> {
    let owner = t.u.symbol(s).owner?;
    path_in(t, t.u.symbol(s).name.clone(), owner)
}

/// The path dotty prints for candidate `s` of the search for `formal` in `ctx`: its `static_path`,
/// or, for an implicit a class defines and an object of the implicit scope of `formal` inherits,
/// the path of the object with its name, as `pkg.Impl.semiFor` for `object Impl extends
/// Instances`; `None` for such an implicit also visible in `ctx`, as through an import.
fn candidate_path(t: &mut Typer<'_>, s: SymbolId, formal: TypeId, ctx: Ctx) -> Option<String> {
    if let Some(path) = static_path(t, s) {
        return Some(path);
    }
    if inherited_and_visible(t, s, ctx) {
        return None;
    }
    let scope = t.implicit_scope(formal).ok()?;
    let prefix = scope.into_iter().find(|c| c.sym == s)?.prefix?;
    let object = t.u.sym_of(prefix)?;
    let class = match t.u.is_module_class(object) {
        true => object,
        false => t.u.module_class(object)?,
    };
    path_in(t, t.u.symbol(s).name.clone(), class)
}

/// Whether candidate `s` has no `static_path` and is visible in `ctx`, as an implicit of a class
/// imported from an object that inherits it, whose path dotty prints by that object.
pub fn inherited_and_visible(t: &mut Typer<'_>, s: SymbolId, ctx: Ctx) -> bool {
    static_path(t, s).is_none()
        && t.contextual_implicits(ctx, &mut |_, _| true).is_ok_and(|v| v.iter().flatten().any(|c| c.sym == s))
}

/// The path dotty prints for a member `name` of `owner`, an object nested only in objects of a
/// package; `None` for another owner or the `scala` package.
fn path_in(t: &mut Typer<'_>, name: String, mut owner: SymbolId) -> Option<String> {
    let mut names = vec![name];
    while t.u.is_module_class(owner) {
        let name = t.u.symbol(owner).name.clone();
        if !tasty::is_package_object_name(&name) {
            names.push(tasty::module_name(&name)?.to_owned());
        }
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
