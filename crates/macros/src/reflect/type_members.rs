// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The type and field members of classes and types in `quotes.reflect`, and the objects
//! `Symbol.requiredModule` looks up.

use super::Fallible;
use super::package_values::Seen;
use super::static_ref::Required;
use crate::host::Host;
use tasty::tags::OPAQUE;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Host {
    /// `Symbol.typeMembers`: those of class `s`, else those of the type `s` stands for.
    pub fn type_members(&mut self, s: SymbolId) -> Fallible<Vec<SymbolId>> {
        if self.u.is_class(s) || !self.u.symbol(s).kind.is_type() {
            return self.members(s, |k| k.is_type(), None);
        }
        let info = self.declaring_info(s, "types");
        let found = self.members_of_type(info)?;
        let mut order = Vec::new();
        self.type_sorted_parents(info, &mut order);
        Ok(self.sorted_members(found, &order))
    }

    /// Determines the info whose declarations of kind `what` those of type or value `s` are: its
    /// own, of an opaque type its right-hand side, for its fields its bounds (dotty's
    /// `unforcedDecls`, which has no prefix to see through).
    pub fn declaring_info(&mut self, s: SymbolId, what: &str) -> TypeId {
        let info = self.u.info(s);
        if !self.u.symbol(s).flags.has(OPAQUE) {
            return info;
        }
        if what != "fields" {
            return self.u.opaque_rhs(s).unwrap_or(info);
        }
        let any = self.u.defn().any;
        match self.u.opaque_bounds(s) {
            Some((_, hi)) => hi,
            None if self.u.symbol(s).tree.is_some() => self.u.intern_type(Type::Sym(None, any)),
            None => info,
        }
    }

    /// The fields of `s`, named `name` if it is not empty; of a package `package_field_member`'s
    /// for a name, refused for none.
    pub fn field_members(&mut self, s: SymbolId, name: String) -> Fallible<Vec<Seen>> {
        if self.u.symbol(s).kind == Kind::Package && !name.is_empty() {
            self.completed(s)?;
            return Ok(self.package_field_member(s, &name)?.into_iter().collect());
        }
        let name = (!name.is_empty()).then_some(name.as_str());
        let fields = self.members(s, |k| k.is_term() && k != Kind::Def, name)?;
        Ok(fields.into_iter().map(|sym| Seen { sym, package_value: false }).collect())
    }

    pub fn is_alias_type(&mut self, s: SymbolId) -> bool {
        self.u.symbol(s).kind.is_type() && !self.u.is_class(s) && self.u.alias_of(s).is_some()
    }

    pub fn required_module(&mut self, full: String) -> Fallible<Seen> {
        self.required_term(&full, Required::Module)
    }

    /// The members of kinds `of` of the class `lookup_class` gives for `s`, named `name` if given,
    /// as `class_members` gives them, in the order of dotty's `Symbol.typeMembers`: by base class
    /// in the order of `sortedParents`, the type parameters of each first in their order, then
    /// the others by name. Refused as `completed` and `lookup_class` refuse.
    fn members(&mut self, s: SymbolId, of: fn(Kind) -> bool, name: Option<&str>) -> Fallible<Vec<SymbolId>> {
        self.completed(s)?;
        self.not_package(s)?;
        let Some(c) = self.lookup_class(s)? else { return Ok(Vec::new()) };
        let found = self.class_members(c, of, name)?;
        let mut order = Vec::new();
        self.sorted_parents(c, &mut order);
        Ok(self.sorted_members(found, &order))
    }

    /// The members of class `s` of kinds `of`, types or terms, named `name` if given: for each
    /// name those of kinds `of` among the members `members_by_name` merges; refused as it refuses.
    pub fn class_members(
        &mut self,
        s: SymbolId,
        of: fn(Kind) -> bool,
        name: Option<&str>,
    ) -> Fallible<Vec<SymbolId>> {
        let types = of(Kind::Type);
        let names = match name {
            Some(n) => vec![n.to_string()],
            None => self.member_names(s, of),
        };
        let mut found = Vec::new();
        for n in names {
            let members = self.members_by_name(s, &n, types)?;
            found.extend(members.into_iter().filter(|&d| of(self.u.symbol(d).kind)));
        }
        Ok(found)
    }

    /// `found` in the order of dotty's `Symbol.typeMembers`: by owner in the order of `order`,
    /// the type parameters of each first in their order, then the others by name.
    fn sorted_members(&mut self, mut found: Vec<SymbolId>, order: &[SymbolId]) -> Vec<SymbolId> {
        found.sort_by_key(|&d| {
            let sym = self.u.symbol(d);
            let placement = sym.owner.and_then(|o| order.iter().position(|&c| c == o)).unwrap_or(usize::MAX);
            let param = sym.kind == Kind::TypeParam;
            let index = sym.owner.and_then(|o| self.u.type_params(o).iter().position(|&p| p == d));
            (placement, !param, index, if param { String::new() } else { sym.name.clone() })
        });
        found
    }

    /// Class `c` and its parents' classes, each followed by theirs, each once (dotty's
    /// `sortedParents`).
    pub fn sorted_parents(&mut self, c: SymbolId, order: &mut Vec<SymbolId>) {
        if order.contains(&c) {
            return;
        }
        order.push(c);
        for p in self.u.parents(c) {
            if let Some(pc) = self.u.class_symbol(p) {
                self.sorted_parents(pc, order);
            }
        }
    }
}
