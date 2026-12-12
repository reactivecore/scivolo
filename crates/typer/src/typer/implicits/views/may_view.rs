// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Whether an implicit definition may convert a class to a type with a given member or to a given
//! type, or offer an extension method of that name (dotty's `candidateKind` for a view prototype),
//! decided without searching.

use super::super::super::Typer;
use super::super::super::did_you_mean::{KNOWN_JAVA, OBJECT_MEMBERS, is_jdk};
use super::super::super::java_members::java_members;
use super::super::super::mismatch_args::CallArg;
use super::super::super::type_ops::TypeOps;
use super::super::super::widening::{is_numeric, widens};
use super::super::scope::ImplicitScope;
use super::Goal;
use super::view_kinds::{apply_may_view, is_view_type, opaque_no_view, value_core};
use crate::ctx::Ctx;
use crate::protected_access::in_jdk_package;
use tasty::{Binding, Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Tells whether an implicit of `ctx` or of the implicit scope of `site`, or an extension
    /// method of an object of that scope, may give class `q` of type `site` member `name` (dotty's
    /// `tryExtensionOrConversion` once the extension methods visible by name failed), one that
    /// may accept `arg` if given (`view_misses_arg`); an inaccessible implicit left out, as
    /// javalib's `_string2string` from user code.
    pub fn may_view_member(
        &mut self,
        q: SymbolId,
        site: TypeId,
        name: &str,
        arg: Option<CallArg>,
        ctx: Ctx,
    ) -> bool {
        self.may_view_from(q, &[site], name, arg, ctx, false)
    }

    /// Tells as `may_view_member` for the implicit scopes of all `sites`; if `no_predef`, left out
    /// for the view search to decide: the visible implicits of `Predef` and its base classes and,
    /// for a numeric class `q`, the conversions of a numeric class's companion, as `int2long`,
    /// whose results have the operators of `q`.
    pub fn may_view_from(
        &mut self,
        q: SymbolId,
        sites: &[TypeId],
        name: &str,
        arg: Option<CallArg>,
        ctx: Ctx,
        no_predef: bool,
    ) -> bool {
        let Ok(visible) = self.contextual_implicits(ctx, &mut |_, _| true) else { return true };
        let predef = no_predef.then(|| self.resolve_full_name("scala.Predef$", true)).flatten();
        let mut candidates = Vec::new();
        for c in visible.into_iter().flatten() {
            let owner = self.u.symbol(c.sym).owner;
            if !owner.zip(predef).is_some_and(|(o, p)| self.u.derives_from(p, o)) {
                candidates.push(c);
            }
        }
        for &site in sites {
            let Ok(scope) = ImplicitScope::of(self, site) else { return true };
            if scope.containers.iter().any(|c| {
                let class = self.u.module_class(c.sym).unwrap_or(c.sym);
                self.class_members(class, name).iter().any(|&m| self.u.symbol(m).is_extension())
            }) {
                return true;
            }
            candidates.extend(scope.implicits);
        }
        if no_predef && is_numeric(&self.u.full_name(q)) {
            candidates.retain(|c| {
                let owner = self.u.symbol(c.sym).owner.map(|o| self.u.full_name(o));
                !owner.is_some_and(|o| is_numeric(o.trim_end_matches('$')))
            });
        }
        candidates.into_iter().any(|c| {
            self.is_accessible_from(c.sym, c.prefix, ctx)
                && self.may_view(c.sym, q, Goal::Member(name))
                && !arg.is_some_and(|a| self.view_misses_arg(c.sym, name, a, ctx))
        })
    }

    /// Tells whether member `m` of an object is an extension method named as `goal`'s member, or
    /// an implicit that may convert class `q` to fit `goal` or offer such an extension method, as
    /// `implicit def toRich(i: Int): RichInt` for `1.max` on `Int`.
    pub fn may_view(&mut self, m: SymbolId, q: SymbolId, goal: Goal) -> bool {
        let sym = self.u.symbol(m);
        if sym.is_extension() {
            return goal.member().is_some_and(|name| sym.name == name);
        }
        if !sym.is_implicit() || !matches!(sym.kind, Kind::Val | Kind::Def) {
            return false;
        }
        self.complete(m);
        if !self.u.symbol(m).is_implicit() {
            return false;
        }
        let info = self.u.info(m);
        let info = self.u.strip_poly(info);
        if let Some(fits) = self.types().method_may_view(info, q, goal) {
            return fits;
        }
        let value = self.strip_implicit(info);
        let value = value_core(self, value);
        let Some(c) = self.u.class_symbol(value) else { return !opaque_no_view(self, value) };
        if let Some(name) = goal.member()
            && self.class_members(c, name).iter().any(|&e| self.u.symbol(e).is_extension())
        {
            return true;
        }
        let is_view = is_view_type(self, value);
        let identity = self.u.applied(value).is_some_and(|(_, args)| args.len() == 2 && args[0] == args[1]);
        is_view
            && !(identity && ["scala.<:<", "scala.=:="].contains(&&*self.u.full_name(c)))
            && apply_may_view(self, value, q, goal)
    }
}

impl TypeOps<'_> {
    /// Tells whether method type `info`, its type parameters stripped, may convert class `q` to fit
    /// `goal` by its one explicit parameter; `None` if `info` has no explicit parameter clause.
    pub fn method_may_view(&mut self, info: TypeId, q: SymbolId, goal: Goal) -> Option<bool> {
        let Binding { params, result, implicit: false, .. } = self.u.method(info)? else { return None };
        let [(_, param)] = *params else { return Some(false) };
        let result = self.strip_implicit(result);
        Some(
            self.may_accept(param, q, matches!(goal, Goal::Conform(_)))
                && match goal {
                    Goal::Conform(to) => self.may_conform(result, param, to),
                    _ => goal.member().is_none_or(|name| self.may_have(result, param, name)),
                },
        )
    }

    /// Tells whether class `q`, whose base classes the universe knows, may conform or widen
    /// numerically (only to a wider class if `widening`) to view parameter type `param`; not to a
    /// class of a package the universe lacks.
    pub fn may_accept(&mut self, param: TypeId, q: SymbolId, widening: bool) -> bool {
        let param = self.u.widen(param);
        let param = self.u.dealias(param);
        match *self.u.ty(param) {
            Type::Or(a, b, _) => return self.may_accept(a, q, widening) || self.may_accept(b, q, widening),
            Type::Annotated(t, _) => return self.may_accept(t, q, widening),
            _ => {}
        }
        let tycon = self.u.applied(param).map_or(param, |(tycon, _)| tycon);
        if let Some((p, n)) = self.u.type_ref(tycon)
            && let package = crate::defn::package_ref(self.u, p)
            && matches!(self.u.ty(package), Type::Package(_) | Type::PackageName(_))
            && self.u.resolve(p, n, true).is_none()
        {
            return false;
        }
        let Some(p) = self.direct_class(param) else { return true };
        let (from, to) = (self.u.full_name(q), self.u.full_name(p));
        let numeric = if widening { widens(&from, &to) } else { is_numeric(&from) && is_numeric(&to) };
        self.u.derives_from(q, p) || numeric
    }

    /// Whether result type `result` of a view of parameter type `param` may have member `name`.
    fn may_have(&mut self, result: TypeId, param: TypeId, name: &str) -> bool {
        let result = self.u.dealias(result);
        if result == param && self.u.param_ref(result).is_some() {
            return false;
        }
        let Some(c) = self.direct_class(result) else { return true };
        self.view_result_names(c).is_none_or(|names| names.iter().any(|n| n == name))
    }

    /// Tells whether result type `result` of a view of parameter type `param` may conform to `to`;
    /// a class type conforms to a match alias application that does not reduce only if `Nothing`
    /// or `Null`, else as `class_may_conform` tells; an opaque result as its right-hand side.
    pub fn may_conform(&mut self, result: TypeId, param: TypeId, to: TypeId) -> bool {
        let result = self.u.dealias(result);
        if result == param && self.u.param_ref(result).is_some() {
            return false;
        }
        let result = self.opaque_rhs_of(result).unwrap_or(result);
        let b = self.u.defn();
        if let Some(r) = self.direct_class(result)
            && self.u.stuck_case(to).is_some()
        {
            return r == b.nothing || r == b.null;
        }
        let to = self.u.dealias(to);
        let Some(r) = self.direct_class(result) else { return true };
        r == b.nothing || r == b.null || self.class_may_conform(r, to).unwrap_or(true)
    }

    /// The names of the members of class `c`, and more; `None` where they are not all known.
    fn view_result_names(&mut self, c: SymbolId) -> Option<Vec<String>> {
        let mut names: Vec<String> = OBJECT_MEMBERS.split_whitespace().map(str::to_owned).collect();
        if let Some(members) = java_members(&self.u.full_name(c)) {
            names.extend(members.map(str::to_owned));
            return Some(names);
        }
        for base in self.u.linearization(c) {
            let full = self.u.full_name(base);
            if let Some(members) = java_members(&full) {
                names.extend(members.map(str::to_owned));
                continue;
            }
            let jdk = in_jdk_package(self.u, base) || self.u.is_from_jdk_jars(base);
            if jdk && is_jdk(&full) && !KNOWN_JAVA.contains(&&*full) {
                return None;
            }
            let decls = self.u.decls(base).ok()?;
            names.extend(decls.iter().map(|&d| self.u.symbol(d).name.clone()));
            for p in self.u.parents(base) {
                if self.u.class_symbol(p).is_none() {
                    let parent = self.class_ref_name(p)?;
                    names.extend(java_members(&parent)?.map(str::to_owned));
                }
            }
        }
        Some(names)
    }

    /// The qualified name of the class type `t` refers to, applied or not, by a package prefix.
    fn class_ref_name(&mut self, t: TypeId) -> Option<String> {
        let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
        let (prefix, name) = self.u.type_ref(tycon)?;
        let prefix = crate::defn::package_ref(self.u, prefix);
        let name = self.u.name(name);
        match *self.u.ty(prefix) {
            Type::Package(p) => Some(format!("{}.{name}", self.u.full_name(p))),
            Type::PackageName(p) => Some(format!("{}.{name}", self.u.name(p))),
            _ => None,
        }
    }
}
