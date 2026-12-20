//! The numbers the macro holds its types by: one per type, so that a `quotes.reflect` operation
//! that leaves a type as it is answers the `TypeRepr` it was given.

use super::Host;
use crate::reflect::Fallible;
use syntax::ast::Span;
use tasty::TypeId;
use typer::Refusal;

impl Host {
    /// Numbers type `t`, with the number it already has if it has one.
    pub fn add_type(&mut self, t: TypeId) -> u32 {
        if let Some(&n) = self.numbers.get(&t) {
            return n;
        }
        let n = self.push_type(t);
        self.numbers.insert(t, n);
        n
    }

    /// Numbers type `t` of a type tree at `span` under a number of its own, which `add_type`
    /// answers for `t` if `t` had no number yet.
    pub fn add_spanned_type(&mut self, t: TypeId, span: Span) -> u32 {
        let n = self.push_type(t);
        self.numbers.entry(t).or_insert(n);
        self.type_spans.insert(n, span);
        n
    }

    /// Numbers type `t` under a number of its own, without a span.
    pub fn add_type_apart(&mut self, t: TypeId) -> u32 {
        self.push_type(t)
    }

    /// Type `id`, the `this` of a package made for a member's prefix as the package's path.
    pub fn type_of(&self, id: u32) -> Fallible<TypeId> {
        let t = self.type_shape_of(id)?;
        Ok(self.package_paths.get(&t).copied().unwrap_or(t))
    }

    /// Finds type `id` as `<:<` and `=:=` compare it: as `type_of`, and a type reference to a package as
    /// the package's path.
    pub fn compared_type_of(&self, id: u32) -> Fallible<TypeId> {
        match self.package_types.contains_key(&id) {
            true => self.numbered(id),
            false => self.type_of(id),
        }
    }

    /// Type `id` as the type tests and extractors see it; refuses a term reference to a type and
    /// a type reference to a term or package.
    pub fn type_shape_of(&self, id: u32) -> Fallible<TypeId> {
        if self.type_term_refs.contains_key(&id) {
            return Err(crate::reflect::TYPE_TERM_REF);
        }
        if self.term_type_refs.contains_key(&id) {
            return Err(crate::reflect::TERM_TYPE_REF);
        }
        if self.package_types.get(&id).is_some_and(|t| !t.is_path()) {
            return Err(crate::reflect::PACKAGE_TYPE_REF);
        }
        self.numbered(id)
    }

    /// Finds type `id` as the host numbered it, a package's path for each of its types numbered apart.
    pub fn numbered(&self, id: u32) -> Fallible<TypeId> {
        self.types.get(id as usize).copied().ok_or(Refusal::internal("a Type the frontend did not make"))
    }

    /// Numbers `t` as `with_own_binder` gives it, also under the type it gives.
    fn push_type(&mut self, t: TypeId) -> u32 {
        let own = self.with_own_binder(t);
        self.types.push(own);
        let n = self.types.len() as u32 - 1;
        if own != t {
            self.numbers.entry(own).or_insert(n);
        }
        n
    }
}
