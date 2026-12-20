// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The member a signed name selects (dotty's `atSignature`).

use super::{Refusal, Unpickler};
use crate::signatures::info_params_sig;
use tasty::tags::TERMREF;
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
            Some(sig) => found.into_iter().filter(|&s| self.is_signed((prefix, s), id, &sig)).collect(),
            None if found.len() == 1 => found,
            None => found.into_iter().filter(|&s| !self.is_method_with_params(s)).collect(),
        };
        match matching[..] {
            [s] => Ok(s),
            [] => Err("selection of an unknown member read from TASTy"),
            _ => super::concrete::merged(self.u, prefix, &matching)
                .ok_or("selection of an overloaded member read from TASTy"),
        }
    }

    /// Checks whether method `s` of `prefix` has the parameter signature `sig` of the name at `id`.
    fn is_signed(&mut self, (prefix, s): (TypeId, SymbolId), id: NodeId, sig: &[String]) -> bool {
        self.u.symbol(s).kind == Kind::Def
            && (self.pickled_params_sig(s) == sig
                || self.tag(id) == TERMREF && self.seen_params_sig(prefix, s) == sig)
    }

    /// Determines the parameter part of the signature of method `s` as a member of `prefix`, as
    /// dotty signs the reference `prefix.s`: `ClassTag` for the `Ev[A]` of a factory's method
    /// where `Ev` is `ClassTag`.
    fn seen_params_sig(&mut self, prefix: TypeId, s: SymbolId) -> Vec<String> {
        let info = match self.u.package_of(prefix) {
            Some(_) => self.u.info(s),
            None => self.u.member_info(prefix, s),
        };
        info_params_sig(self.u, info)
    }

    /// Whether `s` is a method with parameter lists, whose selections are signed (unlike dotty's
    /// `Signature.NotAMethod`).
    fn is_method_with_params(&mut self, s: SymbolId) -> bool {
        let info = self.u.info(s);
        self.u.symbol(s).kind == Kind::Def
            && matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
    }
}
