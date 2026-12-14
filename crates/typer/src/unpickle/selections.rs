// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! Identifiers and selections, members resolved by name and signature (dotty's `IDENT`,
//! `completeSelect`, `SELECTin`, `QUALTHIS`).

use super::{Refusal, Unpickler};
use crate::defn::{ref_type, type_ref};
use crate::signatures::params_sig;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::stability::is_stable_member;
use names::nme;
use tasty::tags::*;
use tasty::{Kind, NodeId, SymbolId, Type, TypeId};

impl Unpickler<'_> {
    /// `IDENT`: an identifier of the type the tree states, without a symbol if that is not a
    /// reference, as of `n` in `@ann(n)` mapped to `1`; a wildcard, also `_*` of a sequence
    /// pattern, without a symbol of its own.
    pub fn ident(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let tpe = self.ty(self.kids(id)[0]);
        let tpe = self.resolved(tpe);
        let name = self.tname(id, false);
        if [nme::WILDCARD, nme::WILDCARD_STAR].contains(&self.name(id).as_str()) {
            let sym = match self.u.type_ref(tpe) {
                Some((p, n)) => self.u.resolve(p, n, true),
                None => self.u.sym_of(tpe),
            };
            return Ok(self.bare(T::Ident { name }, Some(tpe), sym));
        }
        let sym = self.symbol_of(tpe);
        if sym.is_none() && matches!(self.u.ty(tpe), Type::TermRef(..)) {
            return Err("identifier of an unknown symbol read from TASTy");
        }
        Ok(self.bare(T::Ident { name }, Some(tpe), sym))
    }

    /// `SELECT`, `SELECTtpt`: the member of the qualifier's type of the name and signature; the
    /// qualifier of a type projection `A#B` is a type tree.
    pub fn select(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let is_type = self.tag(id) == SELECTtpt;
        let k = self.kids(id)[0];
        let qual = match is_type_tree(self.tag(k)) {
            true => self.tpt(k)?,
            false => self.term(k)?,
        };
        let tpe = self.tpd.tpe(qual);
        let prefix = self.widen_if_unstable(tpe);
        let name = self.name(id);
        let found = match self.u.package_of(prefix) {
            Some(p) => self.u.decls_named(p, &name),
            None => self.u.member_of_type(prefix, &name),
        };
        let refined = is_type && !found.iter().any(|&s| self.u.is_type_symbol(s));
        let n = self.u.intern_name(&name);
        if refined && self.u.refinement_named(prefix, n).is_some() {
            let tpe = self.u.intern_type(Type::TypeRef(prefix, n));
            let name = self.tname(id, true);
            return Ok(self.bare(T::Select { qualifier: qual, name }, Some(tpe), None));
        }
        if !is_type
            && found.is_empty()
            && name == nme::APPLY
            && self.u.poly_function_apply_of(prefix).is_some()
        {
            let tpe = self.u.intern_type(Type::TermRef(prefix, n));
            let name = self.tname(id, false);
            return Ok(self.bare(T::Select { qualifier: qual, name }, Some(tpe), None));
        }
        let (sym, prefix) = match self.at_signature((prefix, found), id, is_type) {
            Ok(sym) => (sym, prefix),
            Err(refusal) => {
                let revealed = self.u.revealed_opaque(prefix).ok_or(refusal)?;
                let found = self.u.member_of_type(revealed, &name);
                (self.at_signature((revealed, found), id, is_type)?, revealed)
            }
        };
        let sym = super::concrete::preferred(self.u, prefix, sym);
        self.check_selected(sym)?;
        Ok(self.selection(id, qual, prefix, sym, is_type))
    }

    /// `SELECTin`: the member of the class the tree states, else of its base classes.
    pub fn select_in(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let qual = self.term(k[0])?;
        let owner = self.ty(k[1]);
        let owner = match self.u.type_ref(owner) {
            Some((p, n)) => self.u.resolve(p, n, true),
            None => self.u.class_symbol(owner),
        };
        let owner = owner.ok_or("selection in an unknown class read from TASTy")?;
        let tpe = self.tpd.tpe(qual);
        let prefix = self.widen_if_unstable(tpe);
        let name = self.name(id);
        let decls = self.u.decls_named(owner, &name);
        let sym = match self.at_signature((prefix, decls), id, false) {
            Ok(s) => s,
            Err(_) => {
                let inherited = self.u.member_where(owner, &name, |u, m| !u.symbol(m).flags.has(PRIVATE));
                self.at_signature((prefix, inherited), id, false)?
            }
        };
        let prefix = self.u.revealed_opaque(prefix).unwrap_or(prefix);
        self.check_selected(sym)?;
        Ok(self.selection(id, qual, prefix, sym, false))
    }

    fn selection(
        &mut self,
        id: NodeId,
        qualifier: TNodeId,
        prefix: TypeId,
        sym: SymbolId,
        is_type: bool,
    ) -> TNodeId {
        let tpe = ref_type(self.u, Some(prefix), sym);
        let name = self.tname(id, is_type);
        self.bare(T::Select { qualifier, name }, Some(tpe), Some(sym))
    }

    /// The one symbol among `found`, members of `prefix`, of the kind, signature and target name
    /// of the name at `id`, several merged as dotty merges the members of an intersection's
    /// sides (dotty's `atSignature`).
    pub fn at_signature(
        &mut self,
        (prefix, found): (TypeId, Vec<SymbolId>),
        id: NodeId,
        is_type: bool,
    ) -> Result<SymbolId, Refusal> {
        let sig = self.signature(id);
        let target = self.target_name(id);
        let found: Vec<SymbolId> = found
            .into_iter()
            .filter(|&s| self.u.is_type_symbol(s) == is_type)
            .filter(|&s| target.is_none() || self.u.symbol(s).target == target)
            .collect();
        let matching: Vec<SymbolId> = match sig {
            Some(sig) => found
                .into_iter()
                .filter(|&s| self.u.symbol(s).kind == Kind::Def && params_sig(self.u, s) == sig)
                .collect(),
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

    /// Whether `s` is a method with parameter lists, whose selections are signed (unlike dotty's
    /// `Signature.NotAMethod`).
    fn is_method_with_params(&mut self, s: SymbolId) -> bool {
        let info = self.u.info(s);
        self.u.symbol(s).kind == Kind::Def
            && matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
    }

    /// `C.this`, its qualifier the untyped name of the class.
    pub fn qual_this(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let qual_id = self.kids(id)[0];
        let class = self.ty(qual_id);
        let cls = self.u.class_symbol(class).ok_or("this of an unknown class read from TASTy")?;
        let tpe = type_ref(self.u, cls);
        let name = self.tname(qual_id, true);
        let qual = self.bare(T::Ident { name }, None, None);
        let qual = self.positioned(qual_id, qual);
        let tpe = self.u.intern_type(Type::This(tpe));
        Ok(self.bare(T::This { qual }, Some(tpe), Some(cls)))
    }

    /// `t` widened while it is a by-name type or a reference to a term that is not stable
    /// (dotty's `widenIfUnstable`), an inline parameter counting as stable, unlike in dotty's
    /// `isStableMember`, as dotty's prefixes of selections in inline bodies show.
    fn widen_if_unstable(&mut self, t: TypeId) -> TypeId {
        if let Some(r) = self.u.by_name(t) {
            return self.widen_if_unstable(r);
        }
        match self.u.sym_ref(t) {
            Some((p, s)) if self.u.symbol(s).kind.is_term() && !self.is_stable(s) => {
                let info = match p.filter(|&p| self.u.package_of(p).is_none()) {
                    Some(p) => self.u.member_info(p, s),
                    None => self.u.info(s),
                };
                self.widen_if_unstable(info)
            }
            _ => t,
        }
    }

    fn is_stable(&mut self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        let inline_param = sym.kind == Kind::Param && sym.flags.has(INLINE);
        if inline_param {
            let info = self.u.info(s);
            return self.u.by_name(info).is_none();
        }
        is_stable_member(self.u, s)
    }
}
