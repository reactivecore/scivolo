// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/core/TypeEval.scala
//! Constant types, through the type operations of `scala.compiletime.ops` on constants (dotty's
//! `TypeComparer.constValue`, `TypeEval.tryCompiletimeConstantFold`): `int`, `long`, `boolean`,
//! `string` and `any`; `float` and `double` are outside the subset.

use super::Inlining;
use crate::typer::{fold_binop, fold_unop};
use names::nme;
use syntax::ast::constant::Constant as C;
use tasty::{Type, TypeId};

impl Inlining<'_> {
    /// The constant `c` with `t <: c.type`: that of a union's equal members, of a member of an
    /// intersection and of the upper bound of an abstract type too.
    pub fn const_value(&mut self, t: TypeId) -> Option<C> {
        if let Some(c) = self.normalized_constant(t) {
            return Some(c);
        }
        let dealiased = self.u.dealias(t);
        match *self.u.ty(dealiased) {
            Type::Or(a, b, _) => {
                let (a, b) = (self.const_value(a)?, self.const_value(b)?);
                (a == b).then_some(a)
            }
            Type::And(a, b) => self.const_value(a).or_else(|| self.const_value(b)),
            _ => {
                let upper = self.u.abstract_upper(dealiased)?;
                self.const_value(upper)
            }
        }
    }

    /// The constant type `t` normalizes to.
    fn normalized_constant(&mut self, t: TypeId) -> Option<C> {
        if let Some(c) = self.constant_of_type(t) {
            return Some(c);
        }
        let d = self.u.dealias(t);
        if d != t {
            return self.normalized_constant(d);
        }
        if let Some(n) = self.u.try_normalize(t).filter(|&n| n != t) {
            return self.normalized_constant(n);
        }
        if let Type::And(a, b) = *self.u.ty(t) {
            return match (self.u.is_subtype(a, b), self.u.is_subtype(b, a)) {
                (true, _) => self.normalized_constant(a),
                (_, true) => self.normalized_constant(b),
                _ => None,
            };
        }
        let (module, name, args) = self.constant_op(t)?;
        fold_type_op(&module, &name, &args)
    }

    /// The object of `scala.compiletime.ops`, the name and the arguments of type `t` if it is an
    /// operation of `scala.compiletime.ops` on constants.
    fn constant_op(&mut self, t: TypeId) -> Option<(String, String, Vec<C>)> {
        let (tycon, args) = self.u.applied(t).map(|(c, a)| (c, a.to_vec()))?;
        let op = self.u.sym_of(tycon)?;
        let owner = self.u.full_name(self.u.symbol(op).owner?);
        let module = owner.strip_prefix("scala.compiletime.ops.")?.strip_suffix('$')?.to_owned();
        let name = self.u.symbol(op).name.clone();
        let args = args.into_iter().map(|a| self.normalized_constant(a)).collect::<Option<_>>()?;
        Some((module, name, args))
    }

    /// Whether `t` has an operation of `scala.compiletime.ops` on constants without a value here.
    pub fn has_unevaluated_op(&mut self, t: TypeId) -> bool {
        if self
            .constant_op(t)
            .is_some_and(|(module, name, args)| fold_type_op(&module, &name, &args).is_none())
        {
            return true;
        }
        let args = self.u.applied(t).map(|(_, args)| args.to_vec()).unwrap_or_default();
        args.into_iter().any(|a| self.has_unevaluated_op(a))
    }
}

/// Type operation `name` of object `module` of `scala.compiletime.ops` applied to `args`.
fn fold_type_op(module: &str, name: &str, args: &[C]) -> Option<C> {
    match (module, name, args) {
        ("any", nme::EQ | nme::NE, [a, b]) if same_kind(a, b) => {
            Some(C::Boolean((a == b) == (name == nme::EQ)))
        }
        ("any" | "int", "ToString", [a]) => to_string(a),
        ("int", "S", [C::Int(n)]) if *n >= 0 && *n < i32::MAX => Some(C::Int(n + 1)),
        ("int", _, [C::Int(_)]) | ("long", _, [C::Long(_)]) => unary(name, &args[0]),
        ("int", _, [C::Int(_), C::Int(_)]) | ("long", _, [C::Long(_), C::Long(_)]) => {
            binary(name, &args[0], &args[1])
        }
        ("boolean", nme::NOT, [C::Boolean(a)]) => Some(C::Boolean(!a)),
        ("boolean", nme::ZAND | nme::ZOR | nme::XOR, [a @ C::Boolean(_), b @ C::Boolean(_)]) => {
            fold_binop(name, a, b)
        }
        ("string", nme::ADD, [a @ C::String(_), b @ C::String(_)]) => fold_binop(nme::ADD, a, b),
        ("string", "Length", [C::String(s)]) => Some(C::Int(s.len() as i32)),
        ("string", "CharAt", [C::String(s), C::Int(i)]) => {
            s.get(usize::try_from(*i).ok()?).map(|&c| C::Char(c))
        }
        ("string", "Substring", [C::String(s), C::Int(b), C::Int(e)]) => {
            let (b, e) = (usize::try_from(*b).ok()?, usize::try_from(*e).ok()?);
            Some(C::String(s.get(b..e)?.iter().copied().collect()))
        }
        _ => None,
    }
}

fn unary(name: &str, a: &C) -> Option<C> {
    match (name, a) {
        ("Abs", C::Int(n)) => Some(C::Int(n.wrapping_abs())),
        ("Abs", C::Long(n)) => Some(C::Long(n.wrapping_abs())),
        ("Negate", _) => fold_unop(nme::UNARY_MINUS, a),
        ("NumberOfLeadingZeros", C::Int(n)) => Some(C::Int(n.leading_zeros() as i32)),
        ("NumberOfLeadingZeros", C::Long(n)) => Some(C::Int(n.leading_zeros() as i32)),
        ("ToInt", _) => fold_unop(nme::TO_INT, a),
        ("ToLong", _) => fold_unop(nme::TO_LONG, a),
        _ => None,
    }
}

fn binary(name: &str, a: &C, b: &C) -> Option<C> {
    let (C::Long(x), C::Long(y)) = (widened(a), widened(b)) else { return None };
    let op = match name {
        "Min" => return Some(narrowed(a, x.min(y))),
        "Max" => return Some(narrowed(a, x.max(y))),
        "BitwiseAnd" => nme::AND,
        "BitwiseOr" => nme::OR,
        nme::ADD
        | nme::MINUS
        | nme::MUL
        | nme::DIV
        | nme::MOD
        | nme::LT
        | nme::GT
        | nme::GE
        | nme::LE
        | nme::XOR => name,
        nme::ASR | nme::LSL | nme::LSR => name,
        _ => return None,
    };
    fold_binop(op, a, b)
}

fn widened(c: &C) -> C {
    match *c {
        C::Int(n) => C::Long(n.into()),
        _ => c.clone(),
    }
}

fn narrowed(like: &C, n: i64) -> C {
    match like {
        C::Int(_) => C::Int(n as i32),
        _ => C::Long(n),
    }
}

/// `a.toString`, `None` for `null`.
fn to_string(a: &C) -> Option<C> {
    (*a != C::Null).then(|| C::String(a.string_value().into()))
}

/// Whether `a` and `b` are constants of one type that is not `Float` or `Double`.
fn same_kind(a: &C, b: &C) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b) && !matches!(a, C::Float(_) | C::Double(_))
}
