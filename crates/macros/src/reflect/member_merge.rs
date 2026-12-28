// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! Which of matching members of a name stands for the others.

use super::Fallible;
use crate::host::Host;
use tasty::{Kind, SymbolId, TypeId};

impl Host {
    /// Merges each of the members `raw` of a name of class `c`, types if `types`, into the first
    /// one before it that it matches, keeping the one `preferred` picks; refused as it refuses.
    pub fn merged_members(
        &mut self,
        c: SymbolId,
        raw: Vec<SymbolId>,
        types: bool,
    ) -> Fallible<Vec<SymbolId>> {
        let site = self.u.this_type(c);
        let mut merged: Vec<SymbolId> = Vec::new();
        for d in raw {
            let first = merged.iter().position(|&m| m == d || types || self.same_member(site, m, d));
            match first {
                Some(i) => merged[i] = self.preferred(c, merged[i], d)?,
                None => merged.push(d),
            }
        }
        Ok(merged)
    }

    /// Picks of matching members `a` and `b` of class `c` the one dotty's `mergeSingleDenot`
    /// keeps: the one `sym_score` scores higher, `a` on a tie.
    fn preferred(&mut self, c: SymbolId, a: SymbolId, b: SymbolId) -> Fallible<SymbolId> {
        if a == b {
            return Ok(a);
        }
        if self.u.is_class(a) && self.u.is_class(b) {
            return Err("a member type that two unrelated classes declare".into());
        }
        let pre = self.u.linearization(c);
        let (kept, other) = if self.sym_score(a, b, &pre) >= 0 { (a, b) } else { (b, a) };
        if self.empty_clause(kept) != self.empty_clause(other) && !self.loosely_nullary(kept, other)? {
            return Err("matching members, one with an empty parameter clause and one without".into());
        }
        Ok(kept)
    }

    /// Whether `a` or `b` matches a method with an empty clause and one without alike (dotty's
    /// `matchNullaryLoosely`): it or a member it overrides is Java-defined, of `Any` or of a
    /// Scala 2 class.
    fn loosely_nullary(&mut self, a: SymbolId, b: SymbolId) -> Fallible<bool> {
        for m in [a, b] {
            let mut related = self.all_overridden_symbols(m)?;
            related.push(m);
            let any = self.u.defn().any;
            let loose = related.into_iter().any(|r| {
                let owner = self.u.symbol(r).owner;
                self.u.is_java_defined(r) || owner == Some(any) || owner.is_some_and(|o| self.u.is_scala2(o))
            });
            if loose {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether method `m` has exactly one parameter clause, an empty one.
    fn empty_clause(&mut self, m: SymbolId) -> bool {
        if self.u.symbol(m).kind != Kind::Def {
            return false;
        }
        let info = self.u.info(m);
        let clauses = self.u.param_clauses(info);
        self.u.poly(info).is_none() && clauses.len() == 1 && clauses[0].1.is_empty()
    }

    /// Whether term members `a` and `b` of `site` are the same member, one overriding the other:
    /// they have one target name and match (dotty's `matches`).
    pub fn same_member(&mut self, site: TypeId, a: SymbolId, b: SymbolId) -> bool {
        if self.u.symbol(a).run_name() != self.u.symbol(b).run_name() {
            return false;
        }
        match (self.u.symbol(a).kind == Kind::Def, self.u.symbol(b).kind == Kind::Def) {
            (true, true) => self.u.matches(site, a, b) || self.is_nullary(a) && self.is_nullary(b),
            (true, false) => self.is_nullary(a),
            (false, true) => self.is_nullary(b),
            (false, false) => true,
        }
    }

    /// Whether method `m` takes no type parameters and no or one empty non-implicit clause.
    fn is_nullary(&mut self, m: SymbolId) -> bool {
        let info = self.u.info(m);
        let clauses = self.u.param_clauses(info);
        self.u.poly(info).is_none()
            && (clauses.is_empty() || clauses.len() == 1 && !clauses[0].0 && clauses[0].1.is_empty())
    }
}
