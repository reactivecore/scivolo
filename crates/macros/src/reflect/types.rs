// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The types of `quotes.reflect`.

use super::constants::encoded;
use super::{Fallible, Refusal, unsupported};
use crate::host::Host;
use names::tpnme;
use tasty::tags::{CLASSconst, GIVEN, IMPLICIT, MUTABLE};
use tasty::{Kind, NO_TYPE, NoVars, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree as T, constant_of};
use vm::Reflected;

impl Host {
    /// `TypeRepr.typeSymbol`, refused as `completed_in` refuses.
    pub fn type_symbol(&mut self, t: TypeId) -> Fallible<Option<SymbolId>> {
        self.completed_in(t)?;
        let lambdas = self.outer_lambdas(t);
        Ok(self.reflect().type_symbol(t, lambdas))
    }

    pub fn term_symbol(&mut self, t: TypeId) -> Fallible<Option<SymbolId>> {
        self.reflect().term_symbol(t)
    }

    pub fn type_args(&mut self, t: TypeId) -> Vec<TypeId> {
        self.reflect().type_args(t)
    }

    /// `TypeRepr.widenTermRefByName`, refused as `completed_in` refuses.
    pub fn widen_term_ref_by_name(&mut self, t: TypeId) -> Fallible<TypeId> {
        self.completed_in(t)?;
        Ok(self.reflect().widen_term_ref_by_name(t))
    }

    /// `TypeRepr.classSymbol`, refused as `completed_in` refuses.
    pub fn class_symbol(&mut self, t: TypeId) -> Fallible<Option<SymbolId>> {
        self.completed_in(t)?;
        let lambdas = self.outer_lambdas(t);
        self.reflect().class_symbol(t, lambdas)
    }

    /// `TypeRepr.baseType`, `NO_TYPE` for a symbol that is no class or a class `t` does not derive
    /// from, that of the result for a type lambda; refused as `completed_in` refuses and where
    /// `may_derive` does not decide it.
    pub fn base_type(&mut self, t: TypeId, base: SymbolId) -> Fallible<TypeId> {
        self.completed_in(t)?;
        if self.u.is_class(base) {
            if let Some(found) = self.u.base_type(t, base) {
                return Ok(found);
            }
            if let Some(upper) = self.lambda_or_upper(t) {
                return self.base_type(upper, base);
            }
            if self.may_derive(t, base) {
                return unsupported("TypeRepr.baseType of a type that may derive from the class");
            }
        }
        Ok(self.u.intern_type(NO_TYPE))
    }

    /// Finds the result of type lambda `t` or the upper bound of abstract type `t`, `None` for
    /// another type.
    fn lambda_or_upper(&mut self, t: TypeId) -> Option<TypeId> {
        let dealiased = self.u.dealias(t);
        match *self.u.ty(dealiased) {
            Type::Lambda { result, .. } => Some(result),
            Type::Sym(..) | Type::TypeRef(..) | Type::Applied(..) => {
                let class = self.u.class_symbol(dealiased).filter(|&c| self.u.is_class(c));
                let abstract_type = class.is_none()
                    && self.u.sym_ref(dealiased).is_none_or(|(_, s)| self.u.is_type_symbol(s));
                let upper = abstract_type.then(|| self.u.upper_step(dealiased)).flatten();
                upper.filter(|&u| u != dealiased)
            }
            _ => None,
        }
    }

    /// Determines whether `t` derives from class `base` or may: a class type if its class does, an
    /// intersection if a part may, a union if both may, an abstract type if its upper bound may, a
    /// type lambda if its result may; yes for another type that stands for no class.
    fn may_derive(&mut self, t: TypeId, base: SymbolId) -> bool {
        let widened = self.u.widen(t);
        let dealiased = self.u.dealias(widened);
        match *self.u.ty(dealiased) {
            NO_TYPE => false,
            Type::And(a, b) => self.may_derive(a, base) || self.may_derive(b, base),
            Type::Or(a, b, _) => self.may_derive(a, base) && self.may_derive(b, base),
            Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Rec(_, p) => self.may_derive(p, base),
            _ => match self.lambda_or_upper(dealiased) {
                Some(upper) => self.may_derive(upper, base),
                None => {
                    let class = self.u.class_symbol(widened).filter(|&c| self.u.is_class(c));
                    class.is_none_or(|c| self.u.derives_from(c, base))
                }
            },
        }
    }

    pub fn select_type(&mut self, t: TypeId, s: SymbolId) -> TypeId {
        self.reflect().select_type(t, s)
    }

    /// `TypeRepr.widen`, refused as `completed_in` refuses.
    pub fn widen(&mut self, t: TypeId) -> Fallible<TypeId> {
        self.completed_in(t)?;
        Ok(self.reflect().widen(t))
    }

    /// `t` dealiased up to a reference to an opaque type.
    pub fn dealias_keep_opaques(&mut self, t: TypeId) -> TypeId {
        self.dealias_keeping(t, true)
    }

    /// Determines whether `a <:< b`; refused where `decided` refuses a `false` and as
    /// `completed_parts` refuses.
    pub fn is_subtype(&mut self, a: TypeId, b: TypeId) -> Fallible<bool> {
        self.completed_parts(a)?;
        self.completed_parts(b)?;
        self.known_refined(a, b)?;
        if let Some(holds) = self.is_subtype_of_none(a, b) {
            return holds;
        }
        let holds = self.u.is_subtype_in(a, b, &mut NoVars);
        self.decided(holds, [a, b])
    }

    /// Determines whether `a =:= b`, refused as `is_subtype` refuses.
    pub fn is_same_type(&mut self, a: TypeId, b: TypeId) -> Fallible<bool> {
        self.completed_parts(a)?;
        self.completed_parts(b)?;
        if [a, b].iter().any(|&t| *self.u.ty(t) == NO_TYPE) {
            return Ok(false);
        }
        let holds = self.u.is_same_type_in(a, b, &mut NoVars);
        self.decided(holds, [a, b])
    }

    /// Determines whether `a <:< b` if one of them is `NO_TYPE`: no type is a subtype of it, it is
    /// one of `Any` and of no other class but maybe `Object`, where it is refused as for other types.
    fn is_subtype_of_none(&mut self, a: TypeId, b: TypeId) -> Option<Fallible<bool>> {
        if *self.u.ty(b) == NO_TYPE {
            return Some(Ok(false));
        }
        if *self.u.ty(a) != NO_TYPE {
            return None;
        }
        let dealiased = self.u.dealias(b);
        let class = self.u.referenced(dealiased).filter(|&c| self.u.is_class(c));
        let (any, object) = (self.u.defn().any, self.u.defn().object);
        Some(match class {
            Some(c) if c == any => Ok(true),
            Some(c) if c != object => Ok(false),
            _ => unsupported("a type check of a missing type"),
        })
    }

    /// The interned identity of `t`, equal for equal types (dotty's `Type.equals`).
    pub fn type_identity(&mut self, t: TypeId) -> i32 {
        t.0 as i32
    }

    /// `t` with each reference to a symbol of `pairs` but `this` replaced by its type.
    pub fn substitute_types(&mut self, t: TypeId, pairs: Vec<(SymbolId, TypeId)>) -> TypeId {
        self.u.map_type(t, &mut |u, part| {
            let s = match *u.ty(part) {
                Type::Sym(_, s) => s,
                Type::TypeRef(..) | Type::TermRef(..) => u.resolve_ref(part)?,
                Type::This(_) => return Some(part),
                _ => return None,
            };
            pairs.iter().find(|&&(from, _)| from == s).map(|&(_, to)| to)
        })
    }

    /// Whether `t` is `PolyFunction { def apply(params): r }` with an erased parameter.
    pub fn is_erased_function_type(&mut self, t: TypeId) -> bool {
        self.u.poly_function_apply(t).is_some_and(|info| self.u.has_erased_params(info))
    }

    /// The constant of constant type `t`, nothing for another type.
    pub fn constant_type(&mut self, t: TypeId) -> Fallible<Reflected> {
        if matches!(*self.u.ty(t), Type::Constant(tag, _) if tag == CLASSconst) {
            return unsupported("ConstantType of a class constant");
        }
        Ok(constant_of(&self.u, t).map_or((Vec::new(), None), encoded))
    }

    pub fn type_constructor_of(&mut self, name: String) -> Fallible<TypeId> {
        self.class_named(&name)
            .ok_or(Refusal::gap("TypeRepr.typeConstructorOf of a class the frontend lacks"))
    }

    /// `holds` of a type check of `types`; a `false` is refused if a type has a part the universe
    /// may not decide: a type variable, a wildcard, an unresolved reference other than to a
    /// refinement's member, a match type, a type parameter of a lambda or method not in the type
    /// or a type not represented.
    pub fn decided(&mut self, holds: bool, types: [TypeId; 2]) -> Fallible<bool> {
        let undecided = types.into_iter().any(|t| {
            let mut binders = Vec::new();
            self.u.any_part_mut(t, &mut |u, part| match *u.ty(part) {
                Type::Lambda { binder, .. } | Type::Poly { binder, .. } | Type::Rec(binder, _) => {
                    binders.push(binder);
                    false
                }
                Type::Local(binder, _) => !binders.contains(&binder),
                Type::Var(_) | Type::Wildcard(_) | Type::Match { .. } => true,
                Type::Other(_) => true,
                Type::PackageName(name) => u.package_or_jdk(name).is_none(),
                Type::TypeRef(p, n) => {
                    let bound = matches!(*u.ty(p), Type::RecThis(b) if binders.contains(&b));
                    !bound && u.resolve_ref(part).is_none() && u.refinement_named(p, n).is_none()
                }
                Type::TermRef(..) => u.resolve_ref(part).is_none(),
                _ => false,
            })
        });
        match !holds && undecided {
            true => unsupported("a type check the frontend cannot decide"),
            false => Ok(holds),
        }
    }

    /// `Refined(tpt, refinements, cls)`: `tpt`'s type refined by each type alias and value in
    /// turn (dotty's `assignType` of a `RefinedTypeTree`); refused for a refinement referring to
    /// `cls`'s `this`, one of a member class, or a value not narrowing the member it refines.
    pub fn refined(&mut self, tpt: TNodeId, cls: SymbolId, defs: Vec<TNodeId>) -> Fallible<TNodeId> {
        let refused =
            Refusal::gap("Refined.apply of a refinement other than a type alias or a narrowing value");
        let parent = self.tpd.tpe(tpt);
        let parent_class = self.u.class_symbol(parent).filter(|&c| self.u.is_class(c));
        let (Some(parent_class), true) = (parent_class, self.u.is_class(cls)) else {
            return unsupported("Refined.apply of a type other than a class reference");
        };
        let mut tpe = parent;
        for &d in &defs {
            let s = self.tpd.sym(d).ok_or(refused)?;
            let (name, info) = (self.u.symbol(s).name.clone(), self.u.info(s));
            let existing = self.u.member(parent_class, &name);
            let flags = self.u.symbol(s).flags;
            let narrows = match (self.tpd.tree(d), self.u.symbol(s).kind) {
                (T::TypeDef { .. }, Kind::Type) => {
                    let lambda = self.u.type_alias(info).is_none_or(|a| self.u.lambda(a).is_some());
                    !lambda && existing.iter().all(|&m| self.u.symbol(m).kind != Kind::Class)
                }
                (T::ValDef { .. }, Kind::Val)
                    if ![MUTABLE, GIVEN, IMPLICIT].iter().any(|&f| flags.has(f)) =>
                {
                    existing.into_iter().all(|m| {
                        let member = self.u.member_info(parent, m);
                        self.u.symbol(m).kind == Kind::Val && self.u.is_subtype(info, member)
                    })
                }
                _ => false,
            };
            let this = self.u.any_part_mut(info, &mut |u, part| {
                u.this_of(part).is_some_and(|c| u.class_symbol(c) == Some(cls))
            });
            if !narrows || this {
                return Err(refused);
            }
            let name = self.u.interned_name(s);
            tpe = self.u.intern_type(Type::Refined(tpe, name, info));
        }
        let refinements = self.tpd.list(&defs);
        Ok(self.tpd.node(T::RefinedTypeTree { tpt, refinements }, self.expansion, Some(tpe), None))
    }

    /// The type of the class of Java name `name`, a primitive type for a primitive's name; `None`
    /// for nested classes.
    fn class_named(&mut self, name: &str) -> Option<TypeId> {
        let primitive = ["boolean", "byte", "short", "char", "int", "long", "float", "double", "void"];
        let full = match primitive.iter().position(|&p| p == name) {
            Some(i) => format!(
                "scala.{}",
                [
                    tpnme::BOOLEAN,
                    tpnme::BYTE,
                    tpnme::SHORT,
                    tpnme::CHAR,
                    tpnme::INT,
                    tpnme::LONG,
                    tpnme::FLOAT,
                    tpnme::DOUBLE,
                    tpnme::UNIT
                ][i]
            ),
            None if name.contains('$') => return None,
            None => name.to_owned(),
        };
        let t = self.u.class_ref(&full);
        self.u.sym_of(t).is_some().then_some(t)
    }
}
