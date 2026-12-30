// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The member a signed name selects (dotty's `atSignature`).

use super::{Refusal, Unpickler};
use crate::signatures::seen_params_sig;
use tasty::tags::{PRIVATE, TERMREF};
use tasty::{Kind, NodeId, SymbolId, Type, TypeId};

impl Unpickler<'_> {
    /// The one symbol among `found`, members of `prefix`, of the kind, signature and target name
    /// of the name at `id`, that of a signed name without one the name itself, several merged as
    /// dotty merges the members of an intersection's sides (dotty's `atSignature`).
    pub fn at_signature(
        &mut self,
        (prefix, found): (TypeId, Vec<SymbolId>),
        id: NodeId,
        is_type: bool,
    ) -> Result<SymbolId, Refusal> {
        let sig = self.signature(id);
        let target = self.target_name(id).or_else(|| sig.is_some().then(|| self.name(id)));
        let found: Vec<SymbolId> = found
            .into_iter()
            .filter(|&s| self.u.is_type_symbol(s) == is_type)
            .filter(|&s| target.as_ref().is_none_or(|t| self.u.symbol(s).run_name() == t))
            .collect();
        let matching: Vec<SymbolId> = match sig {
            Some(sig) => self.signed((prefix, found), (id, target.as_deref()), &sig)?,
            None if found.len() == 1 => found,
            None => found.into_iter().filter(|&s| !self.is_method_with_params(s)).collect(),
        };
        match matching[..] {
            [s] => Ok(s),
            [] => Err("selection of an unknown member read from TASTy"),
            _ => self
                .u
                .merged_member(prefix, &matching)
                .ok_or("selection of an overloaded member read from TASTy"),
        }
    }

    /// Finds the methods among `found`, members of `prefix` of target name `target`, with the
    /// parameter signature `sig` of the name at `id`: of a `TERMREF`, which dotty signs as seen from
    /// its prefix, one so seen, if none is, so inherited, as `f(o: Object)` beside an `f(x: A)` of a
    /// subclass where `A` is `String`; else those so declared.
    fn signed(
        &mut self,
        (prefix, found): (TypeId, Vec<SymbolId>),
        (id, target): (NodeId, Option<&str>),
        sig: &[String],
    ) -> Result<Vec<SymbolId>, Refusal> {
        if self.tag(id) == TERMREF {
            let seen = self.seen_signed(prefix, found.clone(), sig);
            if !seen.is_empty() {
                return Ok(seen);
            }
            let name = self.name(id);
            for class in self.u.base_classes(prefix) {
                let declared = self.u.decls_named(class, &name).into_iter().filter(|&s| {
                    let s = self.u.symbol(s);
                    !s.flags.has(PRIVATE) && target.is_none_or(|t| s.run_name() == t)
                });
                let declared = declared.collect();
                let inherited = self.seen_signed(prefix, declared, sig);
                if !inherited.is_empty() {
                    return Ok(inherited);
                }
            }
        }
        let methods = found.into_iter().filter(|&s| self.u.symbol(s).kind == Kind::Def).collect();
        self.pickled_with(methods, sig)
    }

    /// Retains the methods of `methods` whose parameters as members of `prefix` have signature `sig`,
    /// as dotty signs the reference `prefix.s`: `ClassTag` for the `Ev[A]` of a factory's method
    /// where `Ev` is `ClassTag`.
    fn seen_signed(&mut self, prefix: TypeId, mut methods: Vec<SymbolId>, sig: &[String]) -> Vec<SymbolId> {
        methods.retain(|&s| {
            if self.u.symbol(s).kind != Kind::Def {
                return false;
            }
            let info = match self.u.package_of(prefix) {
                Some(_) => self.u.info(s),
                None => self.u.member_info(prefix, s),
            };
            seen_params_sig(self.u, s, info) == sig
        });
        methods
    }

    /// Whether `s` is a method with parameter lists, whose selections are signed (unlike dotty's
    /// `Signature.NotAMethod`).
    fn is_method_with_params(&mut self, s: SymbolId) -> bool {
        let info = self.u.info(s);
        self.u.symbol(s).kind == Kind::Def
            && matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
    }
}
