// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! Erasure of member types to what a method signature records (dotty's `TypeErasure`, as far
//! as the symbol model reaches), and Scala Native's mangled names from it.

mod applied;
mod binary_names;
mod bounds;
mod bridges;
mod compactify;
mod constructors;
mod erased_params;
mod expand;
mod generic;
mod lub;
mod mangle;
mod poly_functions;
mod scala2;
mod signatures;
mod special;
mod symbols;
mod upper_bounds;
mod value;

use crate::tags::{PARAMsetter, TRAIT};
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId, Universe, defn};
pub use applied::ARRAY_OF_ITSELF;
pub use signatures::{MatchDegree, ParamSig, match_degree};

/// An erased type as Scala Native's backend sees it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Erased {
    /// A primitive, by its mangled letter: `z c b s i j f d`, and Scala Native's raw pointer `R`
    /// and raw size `w`.
    Prim(char),
    Unit,
    Nothing,
    Null,
    /// A class by its binary name, e.g. `scala.Option`, `scala.Predef$`.
    Class(String),
    Array(Box<Erased>),
    /// A value class's value (dotty's `ErasedValueType`): the class's binary name and the
    /// erasure of its underlying value. Only `erase_value` makes it.
    Value(String, Box<Erased>),
}

fn object() -> Erased {
    Erased::object()
}

impl Erased {
    /// Returns the erasure of `java.lang.Object`.
    pub fn object() -> Erased {
        Erased::Class(defn::OBJECT.into())
    }

    /// Returns the erasure of `scala.runtime.BoxedUnit`, a boxed `Unit`.
    pub fn boxed_unit() -> Erased {
        Erased::Class(defn::BOXED_UNIT.into())
    }

    /// Returns the erasure of `java.lang.String`.
    pub fn string() -> Erased {
        Erased::Class(defn::STRING.into())
    }

    /// Returns the erasure of `scala.Function0`, a by-name parameter's.
    pub fn function0() -> Erased {
        Erased::Class(defn::FUNCTION0.into())
    }

    /// Replaces `Unit` by `BoxedUnit`, the erasure of a `Unit` value.
    pub fn boxing_unit(self) -> Erased {
        if self == Erased::Unit { Erased::boxed_unit() } else { self }
    }

    /// Finds the primitive value class this erasure is, `Unit` and Scala Native's raw types
    /// excluded.
    pub fn primitive_class(&self) -> Option<&'static defn::PrimitiveClass> {
        match *self {
            Erased::Prim(c) => defn::PrimitiveClass::of_letter(c),
            _ => None,
        }
    }
}

impl Universe {
    /// The erasure of type `t`.
    pub fn erase(&mut self, t: TypeId) -> Erased {
        match *self.ty(t) {
            Type::Sym(Some(p), s) => self.erase_member(p, s),
            Type::Sym(_, s) => self.erase_symbol(s),
            Type::TypeRef(p, n) => match self.resolve_ref(t) {
                Some(s) => self.erase_member(p, s),
                None => match self.refinement_named(p, n) {
                    Some(info) => self.erase(info),
                    None => match self.unresolved_class(p, self.name(n)) {
                        Some(full) => self.special_class(&full).unwrap_or(Erased::Class(full)),
                        None => object(),
                    },
                },
            },
            Type::TermRef(p, n) => match self.resolve_ref(t) {
                Some(s) => self.erase_member(p, s),
                None => match self.refinement_or_bound_named(p, n) {
                    Some(info) => match *self.ty(info) {
                        Type::ByName(r) => self.erase(r),
                        _ => self.erase(info),
                    },
                    None => object(),
                },
            },
            Type::Applied(tycon, args) => {
                let args = self.types_of(args).to_vec();
                self.erase_applied(tycon, &args)
            }
            Type::This(c) => self.erase_self_type(c).unwrap_or_else(|| self.erase(c)),
            Type::Alias(c)
            | Type::Bounds(_, c)
            | Type::Annotated(c, _)
            | Type::Flexible(c)
            | Type::Rec(_, c) => self.erase(c),
            Type::Match { bound, .. } => match self.try_normalize(t) {
                Some(r) => self.erase(r),
                None => self.erase(bound),
            },
            Type::Refined(p, _, _) => match self.poly_function_apply(t) {
                Some(info) => self.erase_refined_function_apply(info),
                None => self.erase(p),
            },
            Type::Skolem(_, p) => self.erase(p),
            Type::Lambda { result, .. } => self.erase(result),
            Type::ByName(_) => Erased::function0(),
            Type::And(..) if self.scala2_erasure() => self.erase_scala2_and(t),
            Type::And(a, b) => self.erase_and(a, b),
            Type::Or(a, b, _) => self.erase_or(a, b),
            Type::Constant(tag, _) => special::constant(tag),
            Type::Str(_) => Erased::string(),
            Type::Package(pkg) => self.erase_symbol(pkg),
            Type::PackageName(pkg) => Erased::Class(self.name(pkg).to_owned()),
            _ => object(),
        }
    }

    /// The underlying value of value class `c` (a class, not a trait, extending `AnyVal`): its
    /// first class parameter, or a script class's first parameter accessor, unless that has type
    /// `c` itself.
    pub fn underlying(&mut self, c: SymbolId) -> Option<SymbolId> {
        if self.symbol(c).flags.has(TRAIT) {
            return None;
        }
        let any_val = self.defn().any_val?;
        if !self.parents(c).into_iter().any(|p| self.class_symbol(p) == Some(any_val)) {
            return None;
        }
        let value = self.symbol(c).decls.iter().copied().find(|&d| {
            let s = self.symbol(d);
            s.kind == Kind::Param || s.kind == Kind::Val && s.flags.has(PARAMsetter)
        })?;
        let info = self.info(value);
        (self.class_symbol(info) != Some(c)).then_some(value)
    }

    /// The qualified name `prefix.name` stands for when no symbol defines it: a class of a
    /// package the universe lacks, a class nested in one (`Spliterator$OfInt`), or one the
    /// compiler defines.
    pub fn unresolved_class(&self, prefix: TypeId, name: &str) -> Option<String> {
        let (path, in_class) = self.path_name(prefix)?;
        Some(format!("{path}{}{name}", if in_class { '$' } else { '.' }))
    }

    /// The qualified name of a path the universe cannot resolve, and whether it ends in a class
    /// or object (a capitalized term) rather than a package.
    fn path_name(&self, t: TypeId) -> Option<(String, bool)> {
        if let Some(pkg) = self.package_of(t) {
            return Some((self.full_name(pkg), false));
        }
        match *self.ty(t) {
            Type::PackageName(pkg) => Some((self.name(pkg).to_owned(), false)),
            Type::This(c) if matches!(self.ty(c), Type::Package(_)) => self.path_name(c),
            Type::TermRef(p, n) => {
                let (path, in_class) = self.path_name(p)?;
                let sep = if in_class { '$' } else { '.' };
                let n = self.name(n);
                Some((format!("{path}{sep}{n}"), n.starts_with(char::is_uppercase)))
            }
            _ => None,
        }
    }

    /// The qualified name of the class `t` refers to, if it names one.
    fn class_name(&mut self, t: TypeId) -> Option<String> {
        match *self.ty(t) {
            Type::Sym(_, s) if self.symbol(s).kind == Kind::Class => Some(self.full_name(s)),
            Type::TypeRef(p, n) => match self.resolve_ref(t) {
                Some(s) if self.symbol(s).kind == Kind::Class => Some(self.full_name(s)),
                Some(_) => None,
                None => self.unresolved_class(p, self.name(n)),
            },
            _ => None,
        }
    }
}
