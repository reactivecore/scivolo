// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/core/TypeEval.scala
//! `NamedTuple.From[T]` folded (dotty's `isNamedTuple_From` and `fieldsOf`): the fields of a
//! case class, a named tuple itself, or a tuple's elements named `_1`, `_2`, ….

use super::super::Cmp;
use crate::tags::{CASE, CASEaccessor};
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId};
use names::tpnme;

/// How many elements a tuple folded to a named tuple may have.
const MAX_ELEMENTS: usize = 256;

impl Cmp<'_> {
    /// Whether `tycon` is `scala.NamedTuple.From`.
    pub fn is_named_tuple_from(&mut self, tycon: TypeId) -> bool {
        let Some(s) = self.named(tycon).and_then(|n| n.sym) else { return false };
        let owner = self.u.symbol(s).owner;
        self.u.symbol(s).name == "From"
            && owner.is_some_and(|o| self.u.full_name(o) == crate::defn::NAMED_TUPLE_CLASS)
    }

    /// `From[arg]` with `from` the reference to `From`, folded if `arg` is known enough.
    pub fn fields_of(&mut self, from: TypeId, arg: TypeId) -> Option<TypeId> {
        let named = self.named(from)?;
        let (prefix, s) = (named.prefix, named.sym?);
        let owner = self.u.symbol(s).owner?;
        let nt = self
            .u
            .decl(owner, "NamedTuple")
            .ok()?
            .into_iter()
            .find(|&d| self.u.symbol(d).kind == Kind::Type)?;
        let nt = self.u.intern_type(Type::Sym(prefix, nt));
        let widened = self.u.widen(arg);
        let (labels, fields): (Vec<String>, Vec<TypeId>) = match self.u.class_symbol(widened) {
            Some(c)
                if self.u.symbol(c).flags.has(CASE)
                    && self.is_concrete(arg, super::concrete::CONCRETE_DEPTH) =>
            {
                let accessors: Vec<SymbolId> = self.u.symbol(c).decls.clone();
                let accessors = accessors
                    .into_iter()
                    .filter(|&d| self.u.symbol(d).kind.is_term() && self.u.symbol(d).flags.has(CASEaccessor));
                let accessors: Vec<SymbolId> = accessors.collect();
                let labels = accessors.iter().map(|&a| self.u.symbol(a).name.clone()).collect();
                (labels, accessors.into_iter().map(|a| self.u.member_info(widened, a)).collect())
            }
            _ => {
                let d = self.u.dealias(widened);
                if let Type::Applied(tycon, _) = *self.u.ty(d)
                    && self.named(tycon).and_then(|n| n.sym) == self.named(nt).and_then(|n| n.sym)
                {
                    return Some(d);
                }
                let elems = self.tuple_elems(d)?;
                ((1..=elems.len()).map(|i| format!("_{i}")).collect(), elems)
            }
        };
        let labels: Vec<TypeId> = labels.iter().map(|l| self.u.str_type(l)).collect();
        let (labels, fields) = (self.pairs(&labels)?, self.pairs(&fields)?);
        Some(self.u.intern_applied(nt, &[labels, fields]))
    }

    /// The element types of tuple type `t`: a `TupleN` or a `*:` chain ending in `EmptyTuple`,
    /// normalized at each step.
    fn tuple_elems(&mut self, t: TypeId) -> Option<Vec<TypeId>> {
        let (mut out, mut t) = (Vec::new(), t);
        for _ in 0..MAX_ELEMENTS {
            let normal = self.normal(t);
            let d = self.u.dealias(normal);
            let Some((tycon, args)) = self.u.applied(d) else {
                let sym = self.named(d).and_then(|n| n.sym);
                if sym.is_some_and(|s| self.u.full_name(s) == crate::defn::EMPTY_TUPLE) {
                    return Some(out);
                }
                let class = self.u.class_symbol(d)?;
                return (self.u.full_name(class) == crate::defn::EMPTY_TUPLE_CLASS).then_some(out);
            };
            let args = args.to_vec();
            let c = self.u.class_symbol(tycon)?;
            if let Some(pairs) = self.nested_pairs(c, &args) {
                t = pairs;
                continue;
            }
            let [head, tail] = args[..] else { return None };
            if self.u.full_name(c) != "scala.*:" {
                return None;
            }
            out.push(head);
            t = tail;
        }
        None
    }

    /// `elems` as `A *: B *: … *: EmptyTuple`, ending in the value `EmptyTuple`'s type (dotty's
    /// `TypeOps.nestedPairs`).
    fn pairs(&mut self, elems: &[TypeId]) -> Option<TypeId> {
        let scala = self.u.package("scala")?;
        let found = |s: &mut Self, name: &str, kind: Kind, full: &str| {
            let decls = s.u.decl(scala, name).ok()?.into_iter();
            decls.into_iter().find(|&d| s.u.symbol(d).kind == kind && s.u.full_name(d) == full)
        };
        let pair = found(self, "*:", Kind::Class, "scala.*:")?;
        let empty = found(self, tpnme::EMPTY_TUPLE, Kind::Val, crate::defn::EMPTY_TUPLE)?;
        let pair = self.u.intern_type(Type::Sym(None, pair));
        let mut t = self.u.intern_type(Type::Sym(None, empty));
        for &e in elems.iter().rev() {
            t = self.u.intern_applied(pair, &[e, t]);
        }
        Some(t)
    }
}
