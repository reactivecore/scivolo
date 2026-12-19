// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Parents that do not fit together: a trait whose superclass the class's superclass does not
//! extend, a base class seen otherwise than through a case class or the superclass, an argument
//! of a trait parameter that does not fit the parameter's type as the class sees it.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::tags::{ABSTRACT, CASE, CONTRAVARIANT, COVARIANT, PARAMsetter, PRIVATE};
use tasty::{Kind, SymbolId, Type};

impl Typer<'_> {
    /// Reports each trait among parent trees `parents` of class `cls` whose superclass the
    /// superclass of `cls` does not derive from, as `class C extends D with B` for
    /// `trait B extends A` and a `D` that is no `A` (dotty's `checkTraitInheritance`).
    pub fn check_trait_inheritance(&mut self, cls: SymbolId, parents: &[TNodeId]) {
        let Some(csuper) = self.superclass(cls) else { return };
        for &p in parents {
            let Some(tpe) = self.tpd.get(p).tpe else { continue };
            let Some(trait_) = self.u.class_symbol(tpe).filter(|&s| self.u.is_trait(s)) else { continue };
            let Some(psuper) = self.superclass(trait_) else { continue };
            if self.u.derives_from(csuper, psuper)
                || csuper == self.defn.any && self.is_universal_java_trait(trait_)
            {
                continue;
            }
            let (c, t, s) = (self.shown_class(csuper), self.shown_class(trait_), self.shown_class(psuper));
            let msg = format!("illegal trait inheritance: super{c} does not derive from {t}'s super{s}");
            self.error_at(self.tpd.span(p), msg);
        }
    }

    /// Reports at `name_span` a concrete class `cls` that sees a variant base class of its first
    /// case class base otherwise than through that case class, as `class C[+X] extends B[Any]
    /// with A[X]` for `case class B[+X] extends A[X]` (dotty's
    /// `checkCaseClassInheritanceInvariant`).
    pub fn check_case_class_inheritance(&mut self, cls: SymbolId, name_span: Span) {
        let flags = self.u.symbol(cls).flags;
        if flags.has(ABSTRACT) || self.u.is_trait(cls) {
            return;
        }
        let bases = self.u.linearization(cls);
        let Some(&case_cls) = bases.iter().skip(1).find(|&&b| self.u.symbol(b).flags.has(CASE)) else {
            return;
        };
        for base in self.u.linearization(case_cls).into_iter().skip(1) {
            let variant = self.u.type_params(base).into_iter().any(|p| {
                let fl = self.u.symbol(p).flags;
                fl.has(COVARIANT) || fl.has(CONTRAVARIANT)
            });
            if !variant {
                continue;
            }
            let (b, m) = (self.shown_class(base), self.shown_class(case_cls));
            if let Some(msg) = self.variant_inheritance_problem(
                cls,
                base,
                case_cls,
                &format!("base {b}"),
                &format!("case {m}"),
            ) {
                self.error_at(name_span, msg);
            }
        }
    }

    /// The error of class `cls` whose base type of `base` differs from the base type of `base` in
    /// its base type of `middle`, `None` if they are the same or unknown (dotty's
    /// `variantInheritanceProblems`).
    pub fn variant_inheritance_problem(
        &mut self,
        cls: SymbolId,
        base: SymbolId,
        middle: SymbolId,
        base_str: &str,
        middle_str: &str,
    ) -> Option<String> {
        let this = self.u.this_type(cls);
        let super_bt = self.u.base_type(this, middle)?;
        let this_bt = self.u.base_type(this, base)?;
        let combined = self.u.base_type(super_bt, base)?;
        if combined == this_bt || self.u.is_subtype(combined, this_bt) && self.u.is_subtype(this_bt, combined)
        {
            return None;
        }
        let (c, t, b) = (self.shown_class(cls), self.u.show_user(this_bt), self.u.show_user(combined));
        Some(format!(
            "illegal inheritance: {c} inherits conflicting instances of {base_str}.\n\n  Direct basetype: {t}\n  Basetype via {middle_str}: {b}"
        ))
    }

    /// Reports each argument of a trait parameter in parent trees `parents` of class `cls` whose
    /// type does not conform to the parameter's type seen from `cls`, as `new Bar` for `CTrait[Bar]`
    /// where `cls` also extends `CTrait[Foo]` (dotty's `checkParamInits`, without its retry with
    /// arguments substituted for parameters: a dependent parameter type is left unchecked).
    pub fn check_param_inits(&mut self, cls: SymbolId, parents: &[TNodeId]) {
        let this = self.u.this_type(cls);
        for &p in parents {
            let Some(parent) = self.called_class(p).filter(|&c| self.u.is_trait(c)) else { continue };
            let params = self.trait_param_getters(parent);
            let args = call_args(self, p);
            for (&param, &arg) in params.iter().zip(&args) {
                if self.u.symbol(param).flags.has(PRIVATE) {
                    continue;
                }
                self.complete(param);
                let (Some(arg_tpe), param_tpe) = (self.tpd.get(arg).tpe, self.u.member_info(this, param))
                else {
                    continue;
                };
                let arg_tpe = self.zonk(arg_tpe);
                let (arg_elem, param_elem) = (self.repeated_elem(arg_tpe), self.repeated_elem(param_tpe));
                let (a, p) = arg_elem.zip(param_elem).unwrap_or((arg_tpe, param_tpe));
                if self.u.is_subtype(a, p) || self.names_params(param_tpe, &params) {
                    continue;
                }
                let name = self.u.symbol(param).name.clone();
                let (found, expected, c) =
                    (self.u.show_user(arg_tpe), self.u.show_user(param_tpe), self.shown_class(cls));
                let text = format!(
                    "illegal parameter initialization of value {name}.\n\n  The argument passed for value {name} has type: {found}\n  but {c} expects value {name} to have type: {expected}"
                );
                let id = MessageId {
                    code: ErrorMessageId::IllegalParameterInit,
                    kind: "Type Mismatch",
                    explained: true,
                };
                self.error_at(self.tpd.span(arg), Message { text, id: Some(id) });
            }
        }
    }

    /// The superclass of class `cls`: the class of its first parent unless that is a trait
    /// (dotty's `superClass`).
    fn superclass(&mut self, cls: SymbolId) -> Option<SymbolId> {
        let first = self.u.parents(cls).first().copied()?;
        self.u.class_symbol(first).filter(|&c| !self.u.is_trait(c))
    }

    /// Whether trait `t` is `java.io.Serializable` or `java.lang.Comparable`, which a universal
    /// trait may extend.
    fn is_universal_java_trait(&mut self, t: SymbolId) -> bool {
        let serializable = self.defn.java_serializable(self.u).ok();
        let comparable = self.defn.comparable(self.u).ok();
        Some(t) == serializable || Some(t) == comparable
    }

    /// The value parameters of class `t` as its fields, in order (dotty's `paramGetters`).
    pub fn trait_param_getters(&mut self, t: SymbolId) -> Vec<SymbolId> {
        let decls = self.u.decls(t).unwrap_or_default();
        decls
            .into_iter()
            .filter(|&d| {
                let s = self.u.symbol(d);
                s.kind == Kind::Param || s.kind == Kind::Val && s.flags.has(PARAMsetter)
            })
            .collect()
    }

    /// Whether type `t` names one of `params`.
    fn names_params(&mut self, t: tasty::TypeId, params: &[SymbolId]) -> bool {
        self.type_parts(t)
            .into_iter()
            .any(|p| matches!(*self.u.ty(p), Type::Sym(_, s) if params.contains(&s)))
    }
}

/// The value arguments of all clauses of constructor call `call`, in order.
fn call_args(t: &Typer<'_>, mut call: TNodeId) -> Vec<TNodeId> {
    let mut clauses = Vec::new();
    loop {
        match *t.tpd.tree(call) {
            T::Apply { fun, args } => {
                clauses.push(t.tpd.items(args).to_vec());
                call = fun;
            }
            T::TypeApply { fun, .. } => call = fun,
            T::Block { expr, .. } => call = expr,
            _ => break,
        }
    }
    clauses.into_iter().rev().flatten().collect()
}
