// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Whether a value's type determines the type arguments of a type it is tested for (dotty's
//! `typeArgsDeterminable`).

use super::{Typer, narrowing::ConstraintMark};
use tasty::tags::TRAIT;
use tasty::{ANY, Flags, Kind, NOTHING, NameKind, Symbol, SymbolId, Type, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// Determines whether each value of type `x` that is an instance of the class of applied
    /// class type `p` has type `p`: the class applied to fresh variables bounded as its type
    /// parameters, constrained by matching `x` (all arguments of a class's base types, only the
    /// invariant ones of a trait's) and maximized (`maximal_arg`), conforms to `p` (dotty's
    /// `typeArgsDeterminable`). True where `p`'s constructor is no class.
    pub fn type_args_determinable(&mut self, x: TypeId, p: TypeId) -> bool {
        let Some((tycon, arity)) = self.u.applied(p).map(|(c, a)| (c, a.len())) else { return true };
        if self.is_abstract_type(tycon) {
            return true;
        }
        let Some(class) = self.u.class_symbol(tycon) else { return true };
        let params = self.u.type_params(class);
        if params.len() != arity {
            return true;
        }
        let before = ConstraintMark::take(self);

        let (vars, dependent) = self.bounded_vars(tycon, class, &params);
        let list = self.u.intern_types(&vars);
        let p1 = self.u.intern_type(Type::Applied(tycon, list));
        let trait_ = self.u.symbol(class).flags.has(TRAIT);
        let forced = std::mem::replace(&mut self.gadt.force_invariant_refinement, !trait_);
        self.constrain_pattern_type(p1, x);
        self.gadt.force_invariant_refinement = forced;

        let mut unknown = Vec::new();
        for (&s, &t) in params.iter().zip(&vars) {
            let v = self.u.var(t).expect("a fresh variable");
            if self.constraint.instance(v).is_some() {
                continue;
            }
            let arg = match self.maximal_arg(v, self.u.symbol(s).variance()) {
                Some(arg) => arg,
                None if dependent => {
                    let sym = self.unknown_type(s);
                    unknown.push((sym, v));
                    self.u.intern_type(Type::Sym(None, sym))
                }
                None => self.zonked_bounds(v),
            };
            self.constraint.instantiate(v, arg);
        }
        for (sym, v) in unknown {
            let bounds = self.zonked_bounds(v);
            self.u.set_info(sym, bounds);
        }
        let maximized = self.zonk(p1);
        before.rollback(self);
        self.u.has_var(maximized) || self.u.is_subtype(maximized, p)
    }

    /// Generic class `class` with the largest type arguments that values of type `x` may have, each
    /// as `maximal_arg` or a wildcard of its bounds, as `C[Null]` for `C[?] & T` and
    /// `C[-A >: Null]` (dotty's `signature` of a synthetic `unapply`).
    pub fn maximal_class_type(&mut self, class: SymbolId, x: TypeId) -> TypeId {
        let params = self.u.type_params(class);
        let tycon = crate::defn::type_ref(self.u, class);
        let before = ConstraintMark::take(self);

        let (vars, _) = self.bounded_vars(tycon, class, &params);
        let list = self.u.intern_types(&vars);
        let applied = self.u.intern_type(Type::Applied(tycon, list));
        for (a, b) in [(x, applied), (applied, x)] {
            let mark = self.constraint.mark();
            if !self.conforms(a, b) {
                self.constraint.rollback(mark);
            }
        }
        for (&s, &t) in params.iter().zip(&vars) {
            let v = self.u.var(t).expect("a fresh variable");
            if self.constraint.instance(v).is_some() {
                continue;
            }
            let arg = match self.maximal_arg(v, self.u.symbol(s).variance()) {
                Some(arg) => arg,
                None => {
                    let bounds = self.zonked_bounds(v);
                    self.u.intern_type(Type::Wildcard(Some(bounds)))
                }
            };
            self.constraint.instantiate(v, arg);
        }
        let maximized = self.zonk(applied);

        before.rollback(self);
        maximized
    }

    /// Creates a type variable for each type parameter `params` of class `class`, bounded as the
    /// parameter is seen from the prefix of `tycon`; also tells whether a bound refers to a
    /// parameter, as in `trait Ord[+T <: Ord[T]]`.
    fn bounded_vars(&mut self, tycon: TypeId, class: SymbolId, params: &[SymbolId]) -> (Vec<TypeId>, bool) {
        let vars: Vec<TypeId> = params.iter().map(|_| self.constraint.fresh(self.u)).collect();
        let prefix = self.u.sym_ref(tycon).and_then(|(prefix, _)| prefix);
        let outer = self.u.symbol(class).owner.filter(|&o| self.u.is_class(o));

        let mut dependent = false;
        for (&s, &v) in params.iter().zip(&vars) {
            self.complete(s);
            let mut info = self.u.info(s);
            if let (Some(prefix), Some(outer)) = (prefix, outer) {
                info = self.u.as_seen_from(info, prefix, outer);
            }
            let info = self.u.map_type(info, &mut |u, t| {
                let (_, s) = u.sym_ref(t)?;
                let i = params.iter().position(|&p| p == s)?;
                dependent = true;
                Some(vars[i])
            });
            let (lo, hi) = self.u.bounds(info).unwrap_or((NOTHING, ANY));
            self.constraint.declare(self.u, v, lo, hi);
            let _ = self.conforms(lo, v) && self.conforms(v, hi);
        }
        (vars, dependent)
    }

    /// The largest type variable `v` stands for as an argument of variance `variance`: a covariant
    /// one its upper bound, or its lower one where the upper refers to `v` (dotty's
    /// `approximation`), a contravariant one its lower bound, an invariant one its upper bound if
    /// that conforms to the lower one or is a final class; else none (dotty's `maximizeType`).
    fn maximal_arg(&mut self, v: VarId, variance: i32) -> Option<TypeId> {
        let (lo, hi) = self.constraint.bounds(v);
        let (lo, hi) = (self.zonk(lo), self.zonk(hi));
        let var = self.u.intern_type(Type::Var(v));
        let from_above = match variance {
            0 if lo == hi || self.u.is_subtype(hi, lo) || self.is_final_class(hi) => true,
            0 => return None,
            _ => variance > 0,
        };

        let candidates = if from_above { [hi, lo] } else { [lo, NOTHING] };
        let free = candidates.into_iter().find(|&t| !self.types().refers_to_type(t, var));
        Some(free.unwrap_or(NOTHING))
    }

    /// Bounds of variable `v` with the instances of the variables in them.
    fn zonked_bounds(&mut self, v: VarId) -> TypeId {
        let (lo, hi) = self.constraint.bounds(v);
        let (lo, hi) = (self.zonk(lo), self.zonk(hi));
        self.u.intern_type(Type::Bounds(lo, hi))
    }

    /// Creates an abstract type without owner, named as type parameter `param`.
    fn unknown_type(&mut self, param: SymbolId) -> SymbolId {
        let name = self.u.symbol(param).name.clone();
        self.u.define(Symbol {
            name,
            kind: Kind::Type,
            owner: None,
            flags: Flags::default(),
            target: None,
            is_extern: false,
            name_kind: NameKind::Simple,
            decls: Vec::new(),
            tree: None,
        })
    }

    /// Whether the class of `t` is final, a JDK class as in the JDK.
    fn is_final_class(&mut self, t: TypeId) -> bool {
        self.u.class_symbol(t).is_some_and(|c| self.u.is_class_final_as_in_jdk(c))
    }
}
