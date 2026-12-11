// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/core/Flags.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The values of packages in `quotes.reflect`: a package is one symbol here, a value and its
//! package class in dotty; the value's number is the package's with bit `PACKAGE_VALUE` set.

use super::decode::{Args, Decode, Num, symbol};
use super::encode::Encode;
use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::tags::{LAZY, STABLE};
use tasty::{Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree as T};
use vm::Reflected;

/// The bit of a symbol number that marks the value of the package the other bits number.
pub const PACKAGE_VALUE: i32 = 1 << 30;

/// The overlay's kind number of a package value; the other kinds are `Host::symbol_kind`'s.
const PACKAGE_VALUE_KIND: i32 = 7;

/// The operations on the members and declarations of a symbol, their first argument the symbol.
const MEMBER_OPS: [&str; 7] = [
    "declared",
    "declaredMethod",
    "fieldMember",
    "fieldMembers",
    "typeMember",
    "typeMembers",
    "methodMembers",
];

/// A symbol as `quotes.reflect` sees it: a package's value or any symbol.
#[derive(Clone, Copy)]
pub struct Seen {
    pub sym: SymbolId,
    pub package_value: bool,
}

impl Decode for Seen {
    type Out = Seen;
    fn decode(h: &Host, args: &mut Args<'_>) -> Fallible<Seen> {
        let n = Num::decode(h, args)?;
        Ok(Seen { sym: symbol(n)?, package_value: n & PACKAGE_VALUE != 0 })
    }
}

/// Numbers `s` for the overlay; refused for a symbol whose number has bit `PACKAGE_VALUE`.
pub fn number(s: SymbolId) -> Fallible<i32> {
    match s.0 < PACKAGE_VALUE as u32 {
        true => Ok(s.0 as i32),
        false => Err(Refusal::gap("a quotes.reflect symbol numbered 2^30 or above")),
    }
}

impl Encode for Seen {
    fn put(self, h: &mut Host, out: &mut Reflected) -> Fallible<()> {
        let value = if self.package_value { PACKAGE_VALUE } else { 0 };
        (number(self.sym)? | value).put(h, out)
    }
}

impl Encode for Option<Seen> {
    fn put(self, h: &mut Host, out: &mut Reflected) -> Fallible<()> {
        match self {
            Some(s) => s.put(h, out),
            None => (-1).put(h, out),
        }
    }
}

impl Host {
    /// `Symbol.requiredPackage`: the value of the package.
    pub fn required_package_value(&mut self, name: String) -> Fallible<Seen> {
        Ok(Seen { sym: self.required_package(name)?, package_value: true })
    }

    /// `defn.RootPackage`, the value `_root_`.
    pub fn root_package_value(&mut self) -> Seen {
        Seen { sym: self.root_package(), package_value: true }
    }

    /// `Symbol.companionModule` (dotty's `SymDenotation.companionModule`): a package's value for
    /// a package, also for the root class its value `<root>`, which is not `defn.RootPackage`.
    pub fn companion_module_seen(&mut self, s: Option<SymbolId>) -> Option<Seen> {
        match s.map(|s| (s, self.u.symbol(s).kind)) {
            Some((sym, Kind::Package)) => Some(Seen { sym, package_value: true }),
            _ => self.companion_module(s).map(|sym| Seen { sym, package_value: false }),
        }
    }

    /// The kind of `s` as the overlay numbers it, a package value's its own.
    pub fn seen_kind(&self, s: Seen) -> i32 {
        if s.package_value { PACKAGE_VALUE_KIND } else { self.symbol_kind(s.sym) }
    }

    /// `Symbol.flags`: a package value's those of its class with `Lazy` and `StableRealizable`
    /// (dotty's `ModuleValCreationFlags`), but for `defn.RootPackage`'s, which are those of the
    /// class (`PackageCreationFlags`).
    pub fn seen_flags(&mut self, s: Seen) -> u64 {
        let flags = self.flags(s.sym);
        match s.package_value && !self.is_root_package(s.sym) {
            true => flags | 1 << LAZY | 1 << STABLE,
            false => flags,
        }
    }

    /// Determines whether `Symbol.flags` of `s` are all of dotty's: a package's are.
    pub fn seen_flags_known(&mut self, s: Seen) -> Fallible<bool> {
        match self.u.symbol(s.sym).kind {
            Kind::Package => Ok(true),
            _ => self.flags_known(s.sym),
        }
    }

    /// `Symbol.owner`: none for `defn.RootPackage`.
    pub fn seen_owner(&mut self, s: Seen) -> Option<SymbolId> {
        if self.is_root_package(s.sym) { None } else { self.owner_of(s.sym) }
    }

    /// `Symbol.info`, refused for a package value, whose info is the type of its class.
    pub fn seen_info(&mut self, s: Seen) -> Fallible<TypeId> {
        match s.package_value {
            true => Err(Refusal::gap("Symbol.info of a package value")),
            false => self.info(s.sym),
        }
    }

    /// Refuses member operation `op` on a package, its first argument.
    pub fn refuse_package_members(&self, op: &str, args: &[i32]) -> Fallible<()> {
        let Some(&n) = args.first().filter(|_| MEMBER_OPS.contains(&op)) else { return Ok(()) };
        match symbol(n).map(|s| self.u.symbol(s).kind) {
            Ok(Kind::Package) => Err(Refusal::gap("the members and declarations of a package")),
            _ => Ok(()),
        }
    }

    /// `Tree.symbol` of `t`: a package's value for a reference to a package.
    pub fn seen_tree_symbol(&mut self, t: TNodeId) -> Fallible<Option<Seen>> {
        let reference = matches!(self.tpd.tree(t), T::Ident { .. } | T::Select { .. });
        let sym = self.tree_symbol(t)?;
        Ok(sym.map(|sym| Seen { sym, package_value: reference && self.u.symbol(sym).kind == Kind::Package }))
    }
}
