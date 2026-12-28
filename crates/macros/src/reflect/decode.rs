//! The arguments of operations decoded from their numbers and text.

use super::Fallible;
pub use super::positions::At;
use crate::host::Host;
use std::marker::PhantomData;
use tasty::{SymbolId, TypeId};
use typer::Refusal;
use typer::tpd::TNodeId;

/// The numbers and the text of an operation, the numbers from `at` on not yet decoded; `stubs`
/// whether the operation answers stub symbols.
pub struct Args<'a> {
    numbers: &'a [i32],
    at: usize,
    text: &'a [u16],
    stubs: bool,
}

impl<'a> Args<'a> {
    pub fn new(numbers: &'a [i32], text: &'a [u16], stubs: bool) -> Self {
        Args { numbers, at: 0, text, stubs }
    }

    fn next(&mut self) -> Fallible<i32> {
        let n = self.numbers.get(self.at).copied().ok_or(NO_ARGUMENTS)?;
        self.at += 1;
        Ok(n)
    }

    /// Passes symbol argument `s` on, refused if it is a stub the operation does not answer.
    pub fn checked(&self, h: &Host, s: SymbolId) -> Fallible<SymbolId> {
        match !self.stubs && h.is_stub(s) {
            true => Err(super::stubs::STUB_USE),
            false => Ok(s),
        }
    }
}

/// The refusal of an operation with fewer numbers than it takes.
pub const NO_ARGUMENTS: Refusal = Refusal::internal("a quotes.reflect operation without its arguments");

/// A kind of argument and how to decode it.
pub trait Decode {
    type Out;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<Self::Out>;
}

/// A number as it is.
pub struct Num;
/// Two numbers as the low and the high word.
pub struct Bits;
/// A symbol number, refused for `Symbol.noSymbol`.
pub struct Sym;
/// A symbol number as `Sym`, of a symbol the typer has completed.
pub struct KnownSym;
/// A symbol number, `None` for `Symbol.noSymbol`.
pub struct OptSym;
/// A type number.
pub struct Ty;
/// A type number, of a type whose definitions the typer has completed.
pub struct KnownTy;
/// A type number of a type test or extractor.
pub struct TyShape;
/// A type compared with another, a package's path for each reference to the package.
pub struct Compared;
/// An expression number.
pub struct Tree;
/// An expression number, `None` for a negative one.
pub struct OptTree;
/// The text, a lone surrogate replaced.
pub struct Name;
/// The text as UTF-16 units.
pub struct Units;
/// The arguments of kind `K` from here on.
pub struct Rest<K>(PhantomData<K>);

/// An expression number and its tree.
#[derive(Clone, Copy)]
pub struct Expr {
    pub number: i32,
    pub tree: TNodeId,
}

impl Decode for Num {
    type Out = i32;
    fn decode(_: &mut Host, args: &mut Args<'_>) -> Fallible<i32> {
        args.next()
    }
}

impl Decode for At {
    type Out = At;
    fn decode(_: &mut Host, args: &mut Args<'_>) -> Fallible<At> {
        Ok(At { file: args.next()?, start: args.next()?, end: args.next()?, point: args.next()? })
    }
}

impl Decode for Bits {
    type Out = u64;
    fn decode(_: &mut Host, args: &mut Args<'_>) -> Fallible<u64> {
        Ok((args.next()? as u32 as u64) | ((args.next()? as u32 as u64) << 32))
    }
}

impl Decode for Sym {
    type Out = SymbolId;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<SymbolId> {
        let s = symbol(args.next()?)?;
        args.checked(h, s)
    }
}

impl Decode for OptSym {
    type Out = Option<SymbolId>;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<Option<SymbolId>> {
        let s = symbol(args.next()?).ok();
        s.map(|s| args.checked(h, s)).transpose()
    }
}

impl Decode for Ty {
    type Out = TypeId;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<TypeId> {
        h.type_of(args.next()? as u32)
    }
}

impl Decode for KnownSym {
    type Out = SymbolId;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<SymbolId> {
        let s = Sym::decode(h, args)?;
        h.completed(s)?;
        Ok(s)
    }
}

impl Decode for KnownTy {
    type Out = TypeId;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<TypeId> {
        let t = Ty::decode(h, args)?;
        h.known_parts(t)?;
        Ok(t)
    }
}

impl Decode for Compared {
    type Out = TypeId;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<TypeId> {
        h.compared_type_of(args.next()? as u32)
    }
}

impl Decode for TyShape {
    type Out = TypeId;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<TypeId> {
        h.type_shape_of(args.next()? as u32)
    }
}

impl Decode for Tree {
    type Out = TNodeId;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<TNodeId> {
        h.seen_tree(args.next()? as u32)
    }
}

impl Decode for OptTree {
    type Out = Option<TNodeId>;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<Option<TNodeId>> {
        let n = args.next()?;
        (n >= 0).then(|| h.seen_tree(n as u32)).transpose()
    }
}

impl Decode for Expr {
    type Out = Expr;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<Expr> {
        let number = args.next()?;
        Ok(Expr { number, tree: h.seen_tree(number as u32)? })
    }
}

impl Decode for Name {
    type Out = String;
    fn decode(_: &mut Host, args: &mut Args<'_>) -> Fallible<String> {
        Ok(String::from_utf16_lossy(args.text))
    }
}

impl Decode for Units {
    type Out = Vec<u16>;
    fn decode(_: &mut Host, args: &mut Args<'_>) -> Fallible<Vec<u16>> {
        Ok(args.text.to_vec())
    }
}

impl<K: Decode> Decode for Rest<K> {
    type Out = Vec<K::Out>;
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<Vec<K::Out>> {
        let mut rest = Vec::new();
        while args.at < args.numbers.len() {
            rest.push(K::decode(h, args)?);
        }
        Ok(rest)
    }
}

impl<A: Decode, B: Decode> Decode for (A, B) {
    type Out = (A::Out, B::Out);
    fn decode(h: &mut Host, args: &mut Args<'_>) -> Fallible<Self::Out> {
        Ok((A::decode(h, args)?, B::decode(h, args)?))
    }
}

/// Symbol number `n`, the package for a package value's.
pub fn symbol(n: i32) -> Fallible<SymbolId> {
    (n >= 0)
        .then_some(SymbolId((n & !super::package_values::PACKAGE_VALUE) as u32))
        .ok_or(Refusal::gap("a quotes.reflect operation on Symbol.noSymbol"))
}
