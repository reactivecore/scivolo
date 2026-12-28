// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The expected result type of an application: the result approximated and constrained by it
//! (dotty's `resultTypeApprox`, `constrainResult`), normalized for comparing with it (`normalize`).

use super::dependent_params::{clause_param, mentions_clause_params};
use super::param_substitution::substituted;
use super::{Pt, Refusal, Typer};
use tasty::{Binder, NameId, SymbolId, Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Approximates result `result` of the clause of binder `binder` and parameters `params` of
    /// method `meth` by replacing each parameter with a fresh type variable below its type and
    /// `Singleton`, only `Singleton` where its type refers to the clause (dotty's
    /// `resultTypeApprox` with `newDepTypeVar`), with those variables; type members a result read
    /// from TASTy selects by name on a parameter are looked up in its type. `None` unless `pt` is
    /// a type.
    pub fn result_type_approx(
        &mut self,
        result: TypeId,
        (binder, params): (Binder, &[(NameId, TypeId)]),
        meth: Option<SymbolId>,
        pt: Pt,
    ) -> Option<(TypeId, Vec<TypeId>)> {
        let Pt::Type(_) = pt else { return None };

        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let singleton = crate::defn::type_ref(self.u, self.u.defn().singleton);
        let mut vars = Vec::with_capacity(params.len());
        for &(_, p) in params {
            let var = self.constraint.fresh(self.u);
            let p = self.u.by_name(p).unwrap_or(p);
            let hi = match mentions_clause_params(self.u, p, (binder, &names), meth) {
                true => singleton,
                false => self.u.intern_type(Type::And(p, singleton)),
            };
            if let Some(v) = self.u.var(var) {
                self.constraint.add_upper(self.u, v, hi);
                self.constraint.mark_dependent(v);
            }
            vars.push(var);
        }

        let param = |u: &tasty::Universe, part: TypeId| clause_param(u, part, (binder, &names), meth);
        let result = self.u.map_type(result, &mut |u, part| {
            let (pre, name) = u.type_ref(part)?;
            let formal = params[param(u, pre)?].1;
            let name = u.name(name).to_owned();
            let member = u.member_of_type(formal, &name).into_iter().find(|&m| u.is_type_symbol(m))?;
            Some(u.intern_type(Type::Sym(Some(pre), member)))
        });
        Some((substituted(self.u, result, &param, &vars), vars))
    }

    /// Constrains the result of the clause after the leading `using` clauses of `f`, applied in a
    /// context expecting `pt`, before their arguments are searched, unless the arguments are given
    /// (`using`): `new C()` of `class C[T](using T)` (dotty's `constrainResult` in
    /// `adaptNoArgsImplicitMethod`). A result that refers to the parameters, as `q.reflect.Term` of
    /// `def f(using q: Quotes)(t: q.reflect.Term): q.reflect.Term`, does not constrain the type
    /// variables of `pt`: the application does, with the arguments for the parameters.
    pub fn constrain_result_past_using(&mut self, f: crate::tpd::TNodeId, using: bool, pt: Pt) {
        if using || !self.takes_using(f) {
            return;
        }
        let tpe = self.tpd.tpe(f);
        let meth = self.tpd.sym(self.tpd.meth_part(f));
        let mut info = self.method_info(tpe).unwrap_or(tpe);
        let mut binders = Vec::new();
        while let Some(m) = self.u.method(info).filter(|m| m.contextual) {
            binders.push(m.binder);
            info = m.result;
        }
        let Some((binder, result)) = self.u.method(info).map(|m| (m.binder, m.result)) else { return };
        binders.push(binder);

        if let Pt::Type(p) = pt
            && !self.is_fully_defined(p)
        {
            let value = self.wildcard_result(result, meth);
            if binders.into_iter().any(|b| self.mentions_params(value, b, meth)) {
                return;
            }
        }
        let _ = self.constrain_applied_result(meth, result, pt);
    }

    /// Constrains the result type `result` of an application of `meth` to conform to `pt`
    /// (dotty's `constrainResult`), only necessary constraints kept: normalized, a method as the
    /// function it is eta-expanded to, not at all against `Unit`; under a `pt` with type
    /// variables after the implicit clauses, approximated by wildcards where it refers to their
    /// parameters.
    pub fn constrain_applied_result(
        &mut self,
        meth: Option<SymbolId>,
        result: TypeId,
        pt: Pt,
    ) -> Result<(), Refusal> {
        let Pt::Type(p) = pt else { return Ok(()) };
        let p = self.result_pt(meth, result, p);
        let defined = self.is_fully_defined(p);
        let stripped = self.strip_implicit(result);
        let stripped = self.zonk(stripped);
        self.refinement_result(result, meth, pt)?;
        if defined && crate::defn::referenced_class(self.u, p) == Some(self.defn.unit) {
            return Ok(());
        }
        let follow = !self.is_context_function_type(p);
        let value = match defined {
            true => self.proto_normalized((result, meth), p, follow, 8),
            false => {
                let value = match self.refers_to_implicit_params(result, stripped, meth) {
                    true => {
                        let approx = self.wildcard_result(result, meth);
                        self.zonk(approx)
                    }
                    false => stripped,
                };
                self.proto_normalized((value, meth), p, follow, 8)
            }
        };
        if let Some(value) = value {
            self.u.is_necessary_subtype_in(value, p, &mut self.constraint);
        }
        Ok(())
    }

    /// Refuses implicit method type `result` of `meth` under a `pt` with type variables whose
    /// result, approximated by wildcards where it refers to the implicit parameters (as
    /// `constrain_applied_result` constrains by it), selects a type member only a refinement has;
    /// not for one selected on the type variable of a value parameter (`result_type_approx`), as
    /// `that.State` of `def *>(that: Schedule)(implicit t: T): WithState[that.State]`.
    pub fn refinement_result(
        &mut self,
        result: TypeId,
        meth: Option<SymbolId>,
        pt: Pt,
    ) -> Result<(), Refusal> {
        let Pt::Type(p) = pt else { return Ok(()) };
        if self.strip_implicit(result) == result || self.is_fully_defined(p) {
            return Ok(());
        }

        let approx = self.wildcard_result(result, meth);
        let found = self.u.any_part_mut(approx, &mut |u, part| {
            let prefix = u.type_ref(part).map(|(p, _)| p);
            prefix.is_some_and(|p| u.var(p).is_none()) && u.resolve_ref(part).is_none()
        });
        match found {
            true => {
                Err(Refusal::gap("implicit method result selecting a refinement member under type variables"))
            }
            false => Ok(()),
        }
    }

    /// Whether `stripped` refers to a parameter of the leading implicit clauses of `t`.
    fn refers_to_implicit_params(&mut self, mut t: TypeId, stripped: TypeId, meth: Option<SymbolId>) -> bool {
        while let Type::Method { binder, result, implicit: true, .. } = *self.u.ty(t) {
            if self.mentions_params(stripped, binder, meth) {
                return true;
            }
            t = result;
        }
        false
    }

    /// `t` as a value compared with `pt` (dotty's `normalize`): type parameters made type
    /// variables, implicit clauses stripped, a by-name type's result, a method as a function
    /// type, a context function's result unless `t` itself is one and not `follow` (`followIFT`);
    /// `None` where outside the subset (dependent methods). The parameters of `meth`'s implicit
    /// clauses are approximated by wildcards (`wildcard_result`).
    pub fn proto_normalized(
        &mut self,
        (t, meth): (TypeId, Option<SymbolId>),
        pt: TypeId,
        follow: bool,
        depth: u32,
    ) -> Option<TypeId> {
        let depth = depth.checked_sub(1)?;
        match *self.u.ty(t) {
            Type::Poly { binder, params, result } => {
                let names: Vec<NameId> = self.u.params_of(params).iter().map(|&(n, _)| n).collect();
                let vars: Vec<TypeId> = names.iter().map(|_| self.constraint.fresh(self.u)).collect();
                let result = self.instantiate_poly(result, binder, &names, &vars, meth);
                self.proto_normalized((result, meth), pt, true, depth)
            }
            Type::Method { implicit: true, .. } => {
                let result = self.wildcard_result(t, meth);
                self.proto_normalized((result, meth), pt, true, depth)
            }
            Type::Method { binder, params, result, .. } => {
                let (names, mut args): (Vec<NameId>, Vec<TypeId>) =
                    self.u.params_of(params).iter().copied().unzip();
                if self.mentions_clause_params(result, (binder, &names), meth) {
                    return None;
                }
                let rt = self.proto_normalized((result, meth), pt, true, depth)?;
                let empty = args.is_empty();
                args.push(rt);
                let class = self.function_class(args.len() - 1)?;
                let ft = self.u.intern_applied(class, &args);
                Some(if !empty || self.u.is_subtype(ft, pt) { ft } else { rt })
            }
            Type::ByName(r) => self.proto_normalized((r, meth), pt, true, depth),
            _ => match self.context_function_parts(t) {
                Some((_, result)) if follow => self.proto_normalized((result, meth), pt, true, depth),
                _ => Some(t),
            },
        }
    }
}
