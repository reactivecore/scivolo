// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/unpickleScala2/Scala2Unpickler.scala
//! Refinement types of a pickle (dotty's `REFINEDtpe` case of `readType`): the parents
//! intersected, refined by the type members of the refinement class, and type members selected
//! from one (`({ type L[A] = F[A] })#L`).

use super::super::Universe;
use super::super::encoded_names::decode;
use super::format::{
    ALIASsym, CLASSsym, IMPLICITMETHODtpe, METHODtpe, NONEsym, REFINE_CLASS, SINGLEtpe, TYPEsym, VALsym,
};
use super::paths::path_is_read;
use super::{Unpickler, flags as f};
use crate::types::{Type, TypeId};
use rustc_hash::FxHashMap;

impl Unpickler {
    /// Reads a `REFINEDtpe` body ending at `end`: its parents intersected, refined by each
    /// public declaration of its refinement class (a value's field is private): a value `T`, a
    /// parameterless method `=> T` (dotty's `ExprType`). Refuses a structural method with
    /// parameters and a reference to the refinement's `this`, which a `RecType` would bind.
    pub fn refined(&mut self, u: &mut Universe, end: usize) -> Result<TypeId, String> {
        let class = self.buf.nat()?;
        let parents = self.refs(end)?;
        let mut t: Option<TypeId> = None;
        for p in parents {
            let parent = self.ty(u, p)?;
            t = Some(t.map_or(parent, |l| u.types.intern(Type::And(l, parent))));
        }
        let mut t = t.ok_or("a refinement without parents")?;
        for decl in self.refinement_decls(class)? {
            let h = self.header(decl)?;
            if h.flags & f::PRIVATE != 0 {
                continue;
            }
            let info = match h.tag {
                ALIASsym => {
                    let alias = self.ty(u, h.info)?;
                    u.types.intern(Type::Alias(alias))
                }
                TYPEsym => self.ty(u, h.info)?,
                VALsym if !self.has_params(h.info)? => {
                    let t = self.method(u, h.info, None)?;
                    match h.flags & f::STABLE != 0 {
                        true => t,
                        false => u.types.intern(Type::ByName(t)),
                    }
                }
                VALsym => return Err(format!("a structural method `{}`", decode(&h.name))),
                _ => return Err(format!("a structural member `{}`", decode(&h.name))),
            };
            let name = u.types.intern_name(&decode(&h.name));
            t = u.types.intern(Type::Refined(t, name, info));
        }
        Ok(t)
    }

    /// Tells whether symbol entry `sym` is a member of a refinement class of the pickle.
    pub fn is_refinement_member(&mut self, sym: usize) -> Result<bool, String> {
        if !matches!(self.tag(sym)?, TYPEsym | ALIASsym) {
            return Ok(false);
        }
        let owner = self.header(sym)?.owner;
        Ok(self.tag(owner)? == CLASSsym && self.header(owner)?.name == REFINE_CLASS)
    }

    /// The type member named by symbol entry `sym` selected from entry `pre`, a refinement type
    /// or the path to a value of one, applied to `args` and dealiased unless a value of the path
    /// has no type yet (dotty's `select` by name for members of a refinement class).
    pub fn refinement_select(
        &mut self,
        u: &mut Universe,
        pre: usize,
        sym: usize,
        args: &[TypeId],
    ) -> Result<TypeId, String> {
        let path = self.tag(pre)? == SINGLEtpe;
        let prefix = if path { self.check_prefix(u, pre)? } else { Some(self.ty(u, pre)?) };
        let prefix = prefix.ok_or("a refinement member of an object")?;
        let name = u.types.intern_name(&decode(&self.header(sym)?.name));
        let tycon = u.types.intern(Type::TypeRef(prefix, name));
        let t = if args.is_empty() { tycon } else { u.types.intern_applied(tycon, args) };
        Ok(if path_is_read(u, prefix) { u.dealias(t) } else { t })
    }

    /// Whether type entry `i` is a method type with type or value parameters.
    fn has_params(&mut self, i: usize) -> Result<bool, String> {
        Ok(matches!(self.tag(i)?, METHODtpe | IMPLICITMETHODtpe) || !self.poly_params(i)?.is_empty())
    }

    /// The symbol entries the refinement class of entry `class` declares, in pickle order.
    fn refinement_decls(&mut self, class: usize) -> Result<Vec<usize>, String> {
        if self.owned.is_none() {
            let mut owned: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
            for i in 0..self.index.len() {
                if (NONEsym + 1..=VALsym).contains(&self.tag(i)?) {
                    let owner = self.header(i)?.owner;
                    owned.entry(owner).or_default().push(i);
                }
            }
            self.owned = Some(owned);
        }
        let owned = self.owned.as_ref().and_then(|o| o.get(&class));
        Ok(owned.cloned().unwrap_or_default())
    }
}
