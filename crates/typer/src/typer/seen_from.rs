//! Member types as seen from a prefix, normalized: class type parameters resolved through the
//! prefix's base type, applied type lambdas reduced, capture annotations dropped.

use super::Typer;
use super::capture_types::{has_captures, is_retains_like};
use super::effective_constructors::effective_constructor_info;
use super::library_members::members_by_symbol;
use super::skolem_unions::joined_skolems;
use super::type_ops::TypeOps;
use tasty::{Binding, Kind, NameId, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The type of the method `fun_tpe` refers to, as seen from its prefix, read from completed
    /// definitions; remembered unless the universe changes, finding it reports a construct, makes
    /// a binder or reads a definition not completed yet.
    pub fn method_info(&mut self, fun_tpe: TypeId) -> Option<TypeId> {
        let stamp = |t: &Self| (t.u.generation(), t.u.binders_made(), t.reports, t.u.placeholder_reads());
        let before = stamp(self);
        if self.method_infos.0 != before.0 {
            self.method_infos = (before.0, Default::default());
        }
        if let Some(&info) = self.method_infos.1.get(&fun_tpe) {
            return info;
        }
        let info = self.completing(|typer| typer.method_info_found(fun_tpe));
        if stamp(self) == before {
            self.method_infos.1.insert(fun_tpe, info);
        }
        info
    }

    fn method_info_found(&mut self, fun_tpe: TypeId) -> Option<TypeId> {
        if let Some(info) = self.poly_apply_info(fun_tpe) {
            return Some(info);
        }
        let (prefix, s) = self.u.sym_ref(fun_tpe)?;
        self.complete(s);
        let owner = self.u.symbol(s).owner.filter(|&o| self.u.is_class(o) && !self.u.is_module_class(o));
        let inherited = owner.is_some_and(|o| self.u.symbol(o).kind != Kind::Package);
        let seen_from_prefix = match prefix.filter(|&p| !inherited && self.u.package_of(p).is_some()) {
            Some(package) => self.opaque_package_object(package, s),
            None => prefix,
        };
        let seen_from_prefix = seen_from_prefix.map(|p| self.aliased_object(p));
        let seen_from_prefix = seen_from_prefix.map(|p| self.qual_skolem(p, s));
        let info = self.u.named_info(seen_from_prefix, s);
        let info = match self.u.ty(info) {
            Type::Method { .. } | Type::Poly { .. } => {
                let info = members_by_symbol(self.u, info);
                joined_skolems(self.u, info)
            }
            _ => info,
        };
        let info = self.resolve_class_params(info);
        let info = effective_constructor_info(self.u, s, info, prefix);
        Some(self.with_repeated_class(info))
    }

    /// Refers to the object with opaque types that declares `s`, a member selected from `package`,
    /// as `package object p { opaque type T = Int; def t: T = 1 }` for `p.t` (dotty's
    /// `makePackageObjPrefixExplicit`): seen from the package, `T` would keep the object's `this`.
    fn opaque_package_object(&mut self, package: TypeId, s: SymbolId) -> Option<TypeId> {
        if !self.u.sees_opaques(s) {
            return None;
        }
        let object = crate::defn::selected_package_object(self.u, package, s)?;
        let module = self.u.source_module(object)?;
        Some(crate::defn::type_ref(self.u, module))
    }

    /// Determines the object that `p`, a reference to a value whose type is a reference to an
    /// object (such as `scala.package.List`), stands for, seen from the prefix of `p`; `p` otherwise.
    fn aliased_object(&mut self, mut p: TypeId) -> TypeId {
        for _ in 0..8 {
            let Some((prefix, s)) = self.u.sym_ref(p) else { break };
            let sym = self.u.symbol(s);
            if sym.kind != Kind::Val
                || sym.flags.has(tasty::tags::OBJECT)
                || sym.flags.has(tasty::tags::MUTABLE)
            {
                break;
            }
            self.complete(s);
            let info = self.u.named_info(prefix, s);
            match *self.u.ty(info) {
                Type::Sym(_, o) if self.u.symbol(o).flags.has(tasty::tags::OBJECT) => p = info,
                Type::TermRef(..) => p = info,
                _ => break,
            }
        }
        p
    }
}

impl TypeOps<'_> {
    /// Replaces each type parameter of a class `C` in `t`, selected on a prefix other than `this`,
    /// by the argument the prefix's base type `C[..]` gives it, as `A` of `xs: List[Int]` becomes
    /// `Int`, and normalizes the result.
    pub fn resolve_class_params(&mut self, t: TypeId) -> TypeId {
        resolve_class_params(self.u, t)
    }

    /// Normalizes `t`: reduces applied type lambdas and applied aliases of type lambdas (dotty's
    /// `appliedTo`: an alias only if it eta-expands its result), and but in a capture-checked file
    /// (ADR 0126) drops capture-checking annotations (`retains`); an impure function alias only if
    /// its arguments have such annotations.
    pub fn normalized(&mut self, t: TypeId) -> TypeId {
        normalized(self.u, t)
    }
}

/// `t` with each type parameter of a class `C` selected on a prefix other than `this` replaced by
/// the argument other than a wildcard the prefix's base type `C[..]` gives it, then normalized.
pub fn resolve_class_params(u: &mut tasty::Universe, t: TypeId) -> TypeId {
    let t = class_params_resolved(u, t);
    normalized(u, t)
}

fn class_params_resolved(u: &mut tasty::Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let arg = class_param_arg(u, part)?;
        u.bounds(arg).is_none().then_some(arg)
    })
}

/// The argument, a wildcard's bounds among them, that the base type of prefix `pre` gives class
/// type parameter `p` if `t` is `pre.p`, `pre` other than `this`.
pub fn class_param_arg(u: &mut tasty::Universe, t: TypeId) -> Option<TypeId> {
    let Some((Some(pre), p)) = u.sym_ref(t) else { return None };
    u.arg_for_param(pre, p)
}

/// Normalizes `t` as `Typer::normalized`: reduces applied type lambdas and applied aliases of
/// type lambdas, and drops capture-checking annotations but in a capture-checked file.
pub fn normalized(u: &mut tasty::Universe, t: TypeId) -> TypeId {
    normalized_as(u, t, u.modes.keeps_captures)
}

fn normalized_as(u: &mut tasty::Universe, t: TypeId, keep_captures: bool) -> TypeId {
    let mut again = false;
    let out = u.map_type(t, &mut |u, part| {
        if let Some((inner, a)) = u.annotated(part)
            && !keep_captures
            && is_retains_like(u, a)
        {
            return Some(normalized_as(u, inner, false));
        }
        let (tycon, args) = u.applied(part).map(|(tycon, args)| (tycon, args.to_vec()))?;
        let alias = match *u.ty(tycon) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(..) => u.resolve_ref(tycon),
            _ => None,
        };
        let impure = alias.is_some_and(|s| member_of(u, s, "scala", |n| n.starts_with("Impure")));
        let lambda = match alias {
            Some(_) if impure && keep_captures => return None,
            Some(s) if impure => {
                if !args.iter().any(|&a| has_captures(u, a)) {
                    return None;
                }
                again = true;
                u.info(s)
            }
            Some(s) if u.symbol(s).kind == Kind::Type && !u.symbol(s).flags.has(tasty::tags::OPAQUE) => {
                let info = u.info(s);
                let prefix = match *u.ty(tycon) {
                    Type::Sym(p, _) => p,
                    Type::TypeRef(p, _) => Some(p),
                    _ => None,
                };
                let info = match (prefix, u.symbol(s).owner) {
                    (Some(p), Some(o)) if u.symbol(o).kind == Kind::Class => u.as_seen_from(info, p, o),
                    _ => info,
                };
                match *u.ty(info) {
                    Type::Alias(a) => a,
                    Type::Lambda { .. } => info,
                    _ => return None,
                }
            }
            _ => tycon,
        };
        let Binding { binder, params, result, .. } = u.lambda(lambda)?;
        if matches!(u.ty(result), Type::Match { .. }) {
            return None;
        }
        let eta = matches!(u.applied(result), Some((_, rargs))
        if rargs.len() == params.len()
            && rargs.iter().enumerate().all(|(i, &a)| match *u.ty(a) {
                Type::Param(b, k) => b == binder && k == i as u32,
                Type::Local(b, name) => b.0 == binder.0 && name == params[i].0,
                _ => false,
            }));
        if lambda != tycon && !eta && !impure {
            return None;
        }
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        Some(u.subst(result, binder, &names, &args))
    });
    if again { normalized_as(u, out, keep_captures) } else { out }
}

/// Whether `s` is a member of package `pkg` whose name `name` accepts.
pub fn member_of(u: &tasty::Universe, s: SymbolId, pkg: &str, name: impl Fn(&str) -> bool) -> bool {
    name(&u.symbol(s).name) && u.symbol(s).owner.is_some_and(|o| u.package(pkg) == Some(o))
}
