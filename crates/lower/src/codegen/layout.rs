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

/// The conversion of a signed number, or a raw size, to the unsigned one of the same width.
const UNSIGNED_OF: &str = "unsignedOf";

/// The calls `stackalloc`'s size argument is taken through, by owner: conversions between
/// integers and sizes.
const SIZE_CONVERSIONS: [(&str, &[&str]); 4] = [
    (
        "scala.scalanative.runtime.Intrinsics$",
        &[
            "castIntToRawSize",
            "castIntToRawSizeUnsigned",
            "castLongToRawSize",
            "castRawSizeToInt",
            "castRawSizeToLong",
            "castRawSizeToLongUnsigned",
            UNSIGNED_OF,
        ],
    ),
    ("scala.scalanative.unsafe.Size$", &["byteToSize", "shortToSize", "intToSize"]),
    ("scala.scalanative.unsigned.USize$", &["ubyteToUSize", "ushortToUSize", "uintToUSize"]),
    ("scala.scalanative.runtime.package$", &["fromRawSize", "fromRawUSize", "toRawSize"]),
];

/// The boxes of the unsigned numbers narrower than `Int`.
const NARROW_UNSIGNED: [&str; 2] = ["scala.scalanative.unsigned.UByte", "scala.scalanative.unsigned.UShort"];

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
    /// `getUnboxedSize`, which also drops a call with a conversion as its argument and
    /// widens a `UByte` and a `UShort`, also `unsignedOf` a `Byte` or `Short`, as signed numbers).
    fn unboxed_size(&mut self, mut t: TNodeId) -> Result<ValId> {
        let mut unsigned = false;
        loop {
            t = match self.l.tpd.tree(t).clone() {
                Tree::Literal { value: Constant::Int(n) } => {
                    return Ok(self.val(Val::Size(n as i64 as u64)));
                }
                Tree::Block { stats, expr } if stats.is_empty() => expr,
                Tree::Typed { expr, .. } => expr,
                Tree::Apply { fun, args }
                    if let &[arg] = self.l.tpd.items(args)
                        && let Some(conversion) = self.size_conversion(fun) =>
                {
                    unsigned = conversion == UNSIGNED_OF;
                    arg
                }
                _ => break,
            }
        }

        let size = self.gen_expr(t)?;
        let ty = self.val_ty(size);
        let integer = |t: &Type| matches!(t, Type::Byte | Type::Short | Type::Int | Type::Long | Type::Size);
        let (value, value_ty) = match self.pool.ty(ty).clone() {
            Type::Ref { name, .. } if let Some(u) = unboxed(self.pool.top_name(name)).filter(integer) => {
                unsigned = NARROW_UNSIGNED.contains(&self.pool.top_name(name));
                let box_ty = self.ty(Type::Ref { name, exact: false, nullable: true });
                (self.emit(Op::Unbox { ty: box_ty, obj: size }), u)
            }
            t if integer(&t) => (size, t),
            _ => return unsupported(self.l.tpd.span(t), "`stackalloc` of a size that is no integer"),
        };
        if value_ty == Type::Size {
            return Ok(value);
        }

        let narrow = matches!(value_ty, Type::Byte | Type::Short);
        let conv = if unsigned && narrow { Conv::ZSizeCast } else { Conv::SSizeCast };
        let ty = self.ty(Type::Size);
        Ok(self.emit(Op::Conv { conv, ty, value }))
    }

    /// Determines the name of the conversion between integers and sizes the function `fun` is, if
    /// it is one.
    fn size_conversion(&mut self, fun: TNodeId) -> Option<&'static str> {
        let s = self.l.tpd.sym(self.l.tpd.meth_part(fun))?;
        let owner = self.l.u.symbol(s).owner.map(|o| self.l.u.full_name(o))?;
        let name = self.l.u.symbol(s).name.as_str();
        let (_, names) = SIZE_CONVERSIONS.iter().find(|(o, _)| owner == *o)?;
        names.iter().copied().find(|n| *n == name)
    }
}
