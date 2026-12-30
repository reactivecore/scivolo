// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Type relations and queries over the universe and the constraint (dotty's `TypeComparer`), for
//! completed symbols; `Typer`'s methods of the same names forward to the much-used ones.

use super::Typer;
use crate::constraint::Constraint;
use tasty::{ANY, Kind, SymbolId, Type, TypeId, Universe, VarId};

/// The name of the `FunctionN` classes without their arity.
pub const FUNCTION: &str = "Function";
/// The name of the `ContextFunctionN` classes without their arity.
pub const CONTEXT_FUNCTION: &str = "ContextFunction";
/// The name of class `scala.PolyFunction`.
pub const POLY_FUNCTION: &str = "PolyFunction";

pub struct TypeOps<'a> {
    pub u: &'a mut Universe,
    pub constraint: &'a mut Constraint,
}

impl TypeOps<'_> {
    /// Whether `a` conforms to `b`, constraining type variables; a stable path also with its
    /// wildcards captured.
    pub fn conforms(&mut self, a: TypeId, b: TypeId) -> bool {
        self.u.is_subtype_in(a, b, self.constraint) || self.conforms_captured_path(a, b)
    }

    /// Whether `a <: b` without constraining type variables.
    pub fn frozen_conforms(&mut self, a: TypeId, b: TypeId) -> bool {
        self.unconstrained(|t| t.conforms(a, b))
    }

    /// `t` with instantiated type variables replaced by their instances, normalized.
    pub fn zonk(&mut self, t: TypeId) -> TypeId {
        super::zonk::zonked(self.u, self.constraint, t, false)
    }

    /// Whether `t` has no uninstantiated type variables (dotty's `isFullyDefined` with
    /// `ForceDegree.none`).
    pub fn is_fully_defined(&mut self, t: TypeId) -> bool {
        self.open_vars(t).is_empty()
    }

    /// The uninstantiated type variables in `t`.
    pub fn open_vars(&mut self, t: TypeId) -> Vec<VarId> {
        let t = self.zonk(t);
        let mut vars = Vec::new();
        self.u.for_each_part(t, &mut |u, part| {
            if let Some(v) = u.var(part)
                && !vars.contains(&v)
            {
                vars.push(v);
            }
        });
        vars
    }

    /// Whether `t` is `Any`, not an alias of it such as `s.St` of `s: S { type St = Any }`
    /// (dotty's `isExactlyAny`).
    pub fn is_exactly_any(&mut self, t: TypeId) -> bool {
        let sym = match *self.u.ty(t) {
            Type::TypeRef(..) => self.u.resolve_ref(t),
            _ => self.u.sym_of(t),
        };
        t == ANY || sym == Some(self.u.defn().any)
    }

    /// Whether `t` is `Any`, not an alias of it, or a type lambda with such a result, as the upper
    /// bound `[_] =>> Any` of `F[_]`, which is no bound (dotty's `isTopOfSomeKind`).
    pub fn is_top_of_some_kind(&mut self, t: TypeId) -> bool {
        let dealiased = self.u.dealias(t);
        match self.u.lambda(dealiased).map(|l| l.result) {
            Some(result) => self.is_top_of_some_kind(result),
            None => self.is_exactly_any(t),
        }
    }

    pub fn ref_type(&mut self, prefix: Option<TypeId>, sym: SymbolId) -> TypeId {
        crate::defn::ref_type(self.u, prefix, sym)
    }

    /// The info of type member `s` selected on `pre`: that a refinement of `pre`'s type gives it,
    /// else its own.
    pub fn refined_info(&mut self, pre: Option<TypeId>, s: SymbolId) -> TypeId {
        let refined = pre.and_then(|p| self.u.refinement_info(p, s));
        refined.unwrap_or_else(|| self.u.info(s))
    }

    /// Widens `t` to the underlying type of a singleton, a by-name type to its result.
    pub fn widened(&mut self, t: TypeId) -> TypeId {
        let widened = self.u.widen(t);
        self.u.by_name(widened).unwrap_or(widened)
    }

    /// The parts of `t`, `t` included.
    pub fn type_parts(&mut self, t: TypeId) -> Vec<TypeId> {
        let mut parts = Vec::new();
        self.u.for_each_part(t, &mut |_, part| parts.push(part));
        parts
    }

    /// The result of method type `t` after all its clauses.
    pub fn final_result(&mut self, t: TypeId) -> TypeId {
        match *self.u.ty(t) {
            Type::Method { result, .. } | Type::Poly { result, .. } => self.final_result(result),
            Type::ByName(r) => r,
            _ => t,
        }
    }

    /// The type after the leading implicit parameter clauses of `t`, references to their
    /// parameters kept (dotty's `stripInferrable` of a method type).
    pub fn strip_implicit(&mut self, mut t: TypeId) -> TypeId {
        while let Type::Method { result, implicit: true, .. } = *self.u.ty(t) {
            t = result;
        }
        t
    }

    /// The type arguments of `t` if it refers to class `name`.
    pub fn class_args(&mut self, t: TypeId, name: &str) -> Option<Vec<TypeId>> {
        let (tycon, args) = self.u.applied(t).map_or((t, Vec::new()), |(tycon, args)| (tycon, args.to_vec()));
        let class = self.u.class_symbol(tycon)?;
        (self.u.full_name(class) == name).then_some(args)
    }

    /// Finds the class `t` refers to, applied or not; `None` for other types.
    pub fn direct_class(&mut self, t: TypeId) -> Option<SymbolId> {
        let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
        let c = match *self.u.ty(tycon) {
            Type::Sym(_, c) => c,
            Type::TypeRef(p, n) => self.u.resolve(p, n, true)?,
            _ => return None,
        };
        (self.u.symbol(c).kind == Kind::Class).then_some(c)
    }

    /// Whether `t` is a `FunctionN` type.
    pub fn is_function_type(&mut self, t: TypeId) -> bool {
        self.applied_function(t, FUNCTION).is_some()
    }

    /// The parameter and result types of `t` if it is an application of class `scala.{base}N`.
    pub fn applied_function(&mut self, t: TypeId, base: &str) -> Option<(Vec<TypeId>, TypeId)> {
        let t = self.zonk(t);
        let t = self.u.dealias(t);
        let (tycon, args) = self.u.applied(t).map(|(tycon, args)| (tycon, args.to_vec()))?;
        let class = self.u.class_symbol(tycon)?;
        let (&result, params) = args.split_last()?;
        is_numbered_scala_class(self.u, class, base, params.len()).then(|| (params.to_vec(), result))
    }

    /// The symbol reference `t` refers to.
    pub fn referenced(&mut self, t: TypeId) -> Option<SymbolId> {
        match *self.u.ty(t) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, n) => self.u.resolve(p, n, true),
            Type::TermRef(p, n) => self.u.resolve(p, n, false),
            _ => None,
        }
    }
}

/// Tells whether `class` is class `scala.{base}{n}`.
fn is_numbered_scala_class(u: &Universe, class: SymbolId, base: &str, n: usize) -> bool {
    let s = u.symbol(class);
    let canonical = |d: &str| d.bytes().all(|b| b.is_ascii_digit()) && (d == "0" || !d.starts_with('0'));
    s.owner == Some(u.defn().scala)
        && s.name.strip_prefix(base).is_some_and(|d| canonical(d) && d.parse() == Ok(n))
}

impl Typer<'_> {
    pub fn types(&mut self) -> TypeOps<'_> {
        TypeOps { u: self.u, constraint: &mut self.constraint }
    }

    /// Tells whether `a` conforms to `b`, constraining type variables; a comparison that read a
    /// definition not completed yet is repeated after completing it (`conforms_completing`).
    pub fn conforms(&mut self, a: TypeId, b: TypeId) -> bool {
        self.conforms_completing(a, b)
    }

    pub fn zonk(&mut self, t: TypeId) -> TypeId {
        self.types().zonk(t)
    }

    pub fn is_fully_defined(&mut self, t: TypeId) -> bool {
        self.types().is_fully_defined(t)
    }

    pub fn open_vars(&mut self, t: TypeId) -> Vec<VarId> {
        self.types().open_vars(t)
    }

    pub fn is_exactly_any(&mut self, t: TypeId) -> bool {
        self.types().is_exactly_any(t)
    }

    /// Builds the reference to `sym` through `prefix` (`defn::ref_type`), completing the package
    /// object it inserts as prefix.
    pub fn ref_type(&mut self, prefix: Option<TypeId>, sym: SymbolId) -> TypeId {
        let tpe = self.types().ref_type(prefix, sym);
        if let Type::Sym(Some(p), _) = *self.u.ty(tpe)
            && Some(p) != prefix
            && let Type::Sym(_, object) = *self.u.ty(p)
        {
            self.complete(object);
        }
        tpe
    }

    pub fn referenced(&mut self, t: TypeId) -> Option<SymbolId> {
        self.types().referenced(t)
    }

    pub fn value_class(&mut self, t: TypeId) -> Option<String> {
        self.types().value_class(t)
    }

    pub fn type_parts(&mut self, t: TypeId) -> Vec<TypeId> {
        self.types().type_parts(t)
    }

    pub fn final_result(&mut self, t: TypeId) -> TypeId {
        self.types().final_result(t)
    }

    pub fn strip_implicit(&mut self, t: TypeId) -> TypeId {
        self.types().strip_implicit(t)
    }

    pub fn refers_to(&mut self, t: TypeId, syms: &[SymbolId]) -> bool {
        self.types().refers_to(t, syms)
    }

    pub fn function_parts(&mut self, t: TypeId, n: usize) -> Option<(Vec<TypeId>, TypeId)> {
        self.types().function_parts(t, n)
    }

    pub fn context_function_parts(&mut self, t: TypeId) -> Option<(Vec<TypeId>, TypeId)> {
        self.types().context_function_parts(t)
    }

    pub fn context_function_result(&mut self, t: TypeId) -> Option<TypeId> {
        self.types().context_function_result(t)
    }

    pub fn context_result(&mut self, t: TypeId) -> TypeId {
        self.types().context_result(t)
    }

    pub fn has_proto_wildcard(&mut self, t: TypeId) -> bool {
        self.types().has_proto_wildcard(t)
    }

    pub fn is_stable_member(&mut self, s: SymbolId) -> bool {
        self.types().is_stable_member(s)
    }

    pub fn strip_null(&mut self, t: TypeId) -> TypeId {
        self.types().strip_null(t)
    }

    pub fn simplified(&mut self, t: TypeId) -> TypeId {
        self.types().simplified(t)
    }

    pub fn normalized(&mut self, t: TypeId) -> TypeId {
        self.types().normalized(t)
    }

    pub fn resolve_class_params(&mut self, t: TypeId) -> TypeId {
        self.types().resolve_class_params(t)
    }
}
