// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala

use super::Typer;
use tasty::tags::OPAQUE;
use tasty::{Kind, Type, TypeId};

impl Typer<'_> {
    /// `t` with abstract types replaced by their upper bounds, singletons widened and refinements
    /// dropped, in covariant positions and under annotations (dotty's `lift` in `assumedCanEqual`).
    pub fn lifted(&mut self, t: TypeId, depth: u32) -> TypeId {
        let Some(depth) = depth.checked_sub(1) else { return t };
        let node = *self.u.ty(t);
        match node {
            Type::Sym(prefix, s) if matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam) => {
                self.complete(s);
                if let Some(arg) = prefix.and_then(|p| self.u.arg_for_param(p, s)) {
                    let hi = self.u.bounds(arg).map_or(arg, |(_, hi)| hi);
                    let lifted = self.lifted(hi, depth);
                    let open =
                        self.u.sym_of(lifted).is_some_and(|l| self.u.symbol(l).kind == Kind::TypeParam);
                    if lifted != tasty::ANY && !open {
                        return lifted;
                    }
                }
                let info = self.u.info(s);
                match self.u.bounds(info) {
                    Some((lo, hi)) if lo != hi && !self.u.symbol(s).flags.has(OPAQUE) => {
                        self.lifted(hi, depth)
                    }
                    _ => t,
                }
            }
            Type::Sym(..) | Type::TermRef(..) | Type::Constant(..) | Type::Str(_) | Type::This(_)
                if self.u.widen(t) != t =>
            {
                let widened = self.u.widen(t);
                self.lifted(widened, depth)
            }
            Type::Refined(parent, ..) => self.lifted(parent, depth),
            Type::Annotated(inner, _) => {
                let inner = self.lifted(inner, depth);
                self.u.derived_annotated(t, inner)
            }
            Type::Applied(tycon, args) => {
                let variances = self.u.class_symbol(tycon).map(|c| self.u.variances(c)).unwrap_or_default();
                let args: Vec<_> = (0..self.u.types_of(args).len())
                    .map(|i| {
                        let a = self.u.types_of(args)[i];
                        if variances.get(i) == Some(&1) { self.lifted(a, depth) } else { a }
                    })
                    .collect();
                let lifted = self.lifted_constructor(tycon, depth);
                let applied = self.u.intern_applied(lifted, &args);
                match lifted == tycon {
                    true => applied,
                    false => self.u.beta_reduced(applied),
                }
            }
            _ => t,
        }
    }

    /// Type constructor `tycon` lifted as `lifted` lifts a type: an abstract higher-kinded type
    /// member, parameter or refinement member, not opaque, by the type lambda of its upper bound,
    /// as `[X] =>> Any` for `type G[+X]`.
    fn lifted_constructor(&mut self, tycon: TypeId, depth: u32) -> TypeId {
        let node = *self.u.ty(tycon);
        let info = match node {
            Type::Sym(_, s)
                if matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
                    && !self.u.symbol(s).flags.has(OPAQUE) =>
            {
                self.complete(s);
                self.u.info(s)
            }
            Type::TypeRef(p, n) if self.u.resolve_ref(tycon).is_none() => {
                let Some(info) = self.u.refinement_named(p, n) else { return tycon };
                info
            }
            _ => return tycon,
        };
        let info = self.u.lambda_bounds(info);
        match self.u.bounds(info) {
            Some((lo, hi)) if lo != hi && matches!(self.u.ty(hi), Type::Lambda { .. }) => {
                self.lifted(hi, depth)
            }
            _ => tycon,
        }
    }
}
