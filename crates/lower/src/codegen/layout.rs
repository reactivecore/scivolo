// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/PostInlineNativeInterop.scala
//! `sizeOf`, `alignmentOf` and `stackalloc` of a type argument (nscplugin's `genSizeOf`,
//! `genAlignmentOf`, `genStackalloc`, `getUnboxedSize`).

use super::Gen;
use super::c_types::NOT_CONCRETE;
use super::externs::unboxed;
use crate::{Result, unsupported};
use nir::{Conv, Op, Type, Val, ValId};
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree};

/// The owner of the casts between integers and sizes.
const INTRINSICS: &str = "scala.scalanative.runtime.Intrinsics$";

/// The conversion of a signed number, or a raw size, to the unsigned one of the same width.
const UNSIGNED_OF: &str = "unsignedOf";

/// The zero-extending conversion of an `Int` to a raw size.
const INT_TO_SIZE_UNSIGNED: &str = "castIntToRawSizeUnsigned";

/// The box of an unsigned size.
const USIZE: &str = "scala.scalanative.unsigned.USize";

/// The calls `stackalloc`'s size argument is taken through, by owner: conversions between
/// integers and sizes that neither narrow the value below a size nor change how it is extended;
/// of `unsignedOf`, only the one of a raw size.
const SIZE_CONVERSIONS: [(&str, &[&str]); 4] = [
    (
        INTRINSICS,
        &[
            "castIntToRawSize",
            "castLongToRawSize",
            "castRawSizeToLong",
            "castRawSizeToLongUnsigned",
            UNSIGNED_OF,
        ],
    ),
    ("scala.scalanative.unsafe.Size$", &["byteToSize", "shortToSize", "intToSize"]),
    ("scala.scalanative.unsigned.USize$", &["ubyteToUSize", "ushortToUSize", "uintToUSize"]),
    ("scala.scalanative.runtime.package$", &["fromRawSize", "fromRawUSize", "toRawSize"]),
];

/// The boxes of the unsigned numbers but `USize`.
const UNSIGNED: [&str; 4] = [
    "scala.scalanative.unsigned.UByte",
    "scala.scalanative.unsigned.UShort",
    "scala.scalanative.unsigned.UInt",
    "scala.scalanative.unsigned.ULong",
];

impl Gen<'_, '_> {
    /// `sizeOf[T]`, `alignmentOf[T]` or `stackalloc[T](size?)` of `Intrinsics`, `name`, with type
    /// arguments `targs` and arguments `args`.
    pub fn gen_layout_op(
        &mut self,
        name: &str,
        targs: &[tasty::TypeId],
        args: &[TNodeId],
        span: Span,
    ) -> Result<Option<ValId>> {
        let &[tpe] = targs else { return Ok(None) };
        let v = match (name, args) {
            ("sizeOf" | "alignmentOf", []) => {
                if !self.has_layout(tpe) {
                    return unsupported(span, format!("`{name}` of a type whose layout is given by a `Tag`"));
                }
                let ty = self.exact_type(tpe, span)?;
                self.emit(if name == "sizeOf" { Op::SizeOf(ty) } else { Op::AlignmentOf(ty) })
            }
            ("stackalloc", []) | ("stackalloc", [_]) => {
                let full = self.layout_class(tpe).map(|c| self.l.u.full_name(c));
                if NOT_CONCRETE.contains(&full.as_deref().unwrap_or("")) {
                    return unsupported(span, "`stackalloc` of a type that is not concrete");
                }
                if !self.has_layout(tpe) {
                    return unsupported(span, "`stackalloc` of a type whose layout is given by a `Tag`");
                }
                let ty = self.exact_type(tpe, span)?;
                let n = match args {
                    [size] => self.unboxed_size(*size)?,
                    _ => self.val(Val::Size(1)),
                };
                self.emit(Op::Stackalloc { ty, n })
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    /// The size `stackalloc`'s argument `t` stands for, as a `size` (nscplugin's
    /// `getUnboxedSize` as of scala-native/scala-native#5709): drops the conversions of
    /// `SIZE_CONVERSIONS`, takes `castIntToRawSizeUnsigned` of a literal that is not negative as
    /// that size, and widens an unsigned number (`UByte`, `UShort`, `UInt`, `ULong`) with zeros,
    /// a signed one with its sign.
    fn unboxed_size(&mut self, mut t: TNodeId) -> Result<ValId> {
        loop {
            t = match self.l.tpd.tree(t).clone() {
                Tree::Literal { value: Constant::Int(n) } => {
                    return Ok(self.val(Val::Size(n as i64 as u64)));
                }
                Tree::Block { stats, expr } if stats.is_empty() => expr,
                Tree::Typed { expr, .. } => expr,
                Tree::Apply { fun, args } if let &[arg] = self.l.tpd.items(args) => {
                    if let Some(n) = self.unsigned_literal_size(fun, arg) {
                        return Ok(self.val(Val::Size(n)));
                    }
                    if !self.is_size_conversion(fun) {
                        break;
                    }
                    arg
                }
                _ => break,
            }
        }

        let size = self.gen_expr(t)?;
        let ty = self.val_ty(size);
        let integer = |t: &Type| matches!(t, Type::Byte | Type::Short | Type::Int | Type::Long | Type::Size);
        let (value, value_ty, unsigned) = match self.pool.ty(ty).clone() {
            Type::Ref { name, .. } if let Some(u) = unboxed(self.pool.top_name(name)).filter(integer) => {
                let unsigned = UNSIGNED.contains(&self.pool.top_name(name));
                let box_ty = self.ty(Type::Ref { name, exact: false, nullable: true });
                (self.emit(Op::Unbox { ty: box_ty, obj: size }), u, unsigned)
            }
            t if integer(&t) => (size, t, false),
            _ => return unsupported(self.l.tpd.span(t), "`stackalloc` of a size that is no integer"),
        };
        if value_ty == Type::Size {
            return Ok(value);
        }

        let conv = if unsigned { Conv::ZSizeCast } else { Conv::SSizeCast };
        let ty = self.ty(Type::Size);
        Ok(self.emit(Op::Conv { conv, ty, value }))
    }

    /// Determines whether the function `fun` is a conversion `stackalloc`'s size is taken through
    /// (`SIZE_CONVERSIONS`).
    fn is_size_conversion(&mut self, fun: TNodeId) -> bool {
        let Some((owner, name)) = self.method_of(fun) else { return false };
        if !SIZE_CONVERSIONS.iter().any(|(o, names)| owner == *o && names.contains(&name.as_str())) {
            return false;
        }
        if name != UNSIGNED_OF {
            return true;
        }

        let Some(s) = self.l.tpd.sym(self.l.tpd.meth_part(fun)) else { return false };
        let result = self.result_type(s);
        matches!(self.pool.ty(result).clone(), Type::Ref { name, .. } if self.pool.top_name(name) == USIZE)
    }

    /// Determines the size of `castIntToRawSizeUnsigned` (`fun`) of `arg` if `arg` is a literal
    /// that is not negative.
    fn unsigned_literal_size(&mut self, fun: TNodeId, arg: TNodeId) -> Option<u64> {
        let Tree::Literal { value: Constant::Int(n @ 0..) } = self.l.tpd.tree(arg).clone() else {
            return None;
        };
        let (owner, name) = self.method_of(fun)?;
        (owner == INTRINSICS && name == INT_TO_SIZE_UNSIGNED).then_some(n as u64)
    }

    /// Names the owner and the name of the method the function `fun` calls.
    fn method_of(&mut self, fun: TNodeId) -> Option<(String, String)> {
        let s = self.l.tpd.sym(self.l.tpd.meth_part(fun))?;
        let owner = self.l.u.symbol(s).owner.map(|o| self.l.u.full_name(o))?;
        Some((owner, self.l.u.symbol(s).name.as_str().to_string()))
    }
}
