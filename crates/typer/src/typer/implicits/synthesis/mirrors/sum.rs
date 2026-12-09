// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Synthesizer.scala
//   compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala
//! Sum mirrors of sealed classes and enums (dotty's `sumMirror`): the companion or an anonymous
//! class, cast to the mirror type.

use super::child_prefixes::child_prefix;
use super::children::child_type;
use super::formal::MirrorCore;
use super::sources::MirrorSource;
use super::why_not::{MirrorSite, Why, why_not_sum};
use super::{COMPANION_OUTSIDE, MirrorSynthesis, label_pairs};
use crate::defn::MIRROR_SUM;
use crate::tpd::TNodeId;
use crate::typer::paths::MAX_PATH_DEPTH;
use crate::typer::{Refusal, Typer};
use names::nme;
use tasty::tags::{CASE, ENUM, SEALED, SYNTHETIC};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

impl MirrorSynthesis {
    /// Synthesizes the mirror of a sealed trait, sealed abstract class or enum whose children
    /// all have mirrors; `None` for another type.
    pub fn sum(self, t: &mut Typer<'_>, source: MirrorSource) -> Result<Option<TNodeId>, Refusal> {
        let MirrorSource::Class(pre, cls) = source else { return Ok(None) };
        let companion = sum_companion(t, cls);
        if !self.is_generic_sum(t, cls, companion.is_some(), pre)? {
            return Ok(None);
        }
        t.mirrors.push(crate::sbt::MirrorUse { owner: self.ctx.owner, at: self.at, class: cls, sum: true });

        let owner = t.u.symbol(cls).owner;
        let path = pre.filter(|&p| !is_plain_prefix(t.u, p) || is_inheriting_module(t.u, p, owner));
        let children = t.mirror_children(cls)?;
        if t.syms.copy_origins.contains_key(&cls) {
            t.syms.copied_sums.push((cls, self.at));
        }
        let types = self.child_types(t, (path, cls), &children)?;
        let labels: Vec<String> = children.iter().map(|&c| t.u.symbol(c).name.clone()).collect();
        let nested = t.nested_pairs(&types)?;
        let (mono, elem_types) = self.formal.mono_and_elems(t.u, nested);
        let elem_labels = label_pairs(t, &labels)?;
        let label = t.u.symbol(cls).name.clone();
        let core =
            MirrorCore { parent: MIRROR_SUM, mono, label: &label, elems: Some((elem_types, elem_labels)) };
        let cast = self.mirror_type(t, core)?;

        let mirror = match companion {
            Some(module) => {
                let path = t.u.intern_type(Type::Sym(pre, module));
                t.path_tree(path, self.at, MAX_PATH_DEPTH).ok_or(COMPANION_OUTSIDE)?
            }
            None => self.anonymous(t, mono, true)?,
        };
        self.cast(t, mirror, cast)
    }

    /// The types of `children` of sealed class `cls` as elements of its mirror, each selected
    /// from `path` if the class is.
    fn child_types(
        self,
        t: &mut Typer<'_>,
        (path, cls): (Option<TypeId>, SymbolId),
        children: &[SymbolId],
    ) -> Result<Vec<TypeId>, Refusal> {
        let mirrored = self.formal.mirrored;
        let target = t.u.lambda(mirrored).map_or(mirrored, |l| l.result);
        let mut types = Vec::new();
        for &c in children {
            let prefix = match path {
                Some(p) => {
                    let prefix = child_prefix(t.u, p, cls, c);
                    Some(prefix.ok_or(Refusal::gap("sum Mirror of a class selected from a path"))?)
                }
                None => None,
            };
            types.push(child_type(t, c, target, prefix)?);
        }
        Ok(types)
    }
}

/// The companion of sealed class `c` if it is its sum mirror (dotty's `useCompanionAsSumMirror`):
/// for a class of the library, one extending `Mirror.Sum`.
pub fn sum_companion(t: &mut Typer<'_>, c: SymbolId) -> Option<SymbolId> {
    let module = t.u.companion_module(c)?;
    let module_class = t.u.module_class(module)?;
    if t.u.symbol(module_class).flags.has(CASE) {
        return None;
    }
    if t.syms.def_trees.contains_key(&c) {
        return Some(module);
    }
    let sum = t.resolve_full_name(MIRROR_SUM, true)?;
    t.u.derives_from(module_class, sum).then_some(module)
}

impl Typer<'_> {
    /// Lists the children of the sealed class whose companion object has class `module_class`
    /// defined in source, if the object becomes its sum mirror with an `ordinal` that names them
    /// (dotty's `SyntheticMembers.addMirrorSupport`): not a case object, of a sealed class other
    /// than an enum that is a generic sum seen from the object, without an `ordinal` of its own. Empty
    /// for another class.
    pub fn companion_ordinal_children(&mut self, module_class: SymbolId) -> Vec<SymbolId> {
        let Some(linked) = self.u.companion_class(module_class) else { return Vec::new() };
        let flags = self.u.symbol(linked).flags;
        let served = sum_companion(self, linked).and_then(|m| self.u.module_class(m)) == Some(module_class);
        if !flags.has(SEALED) || flags.has(ENUM) || !served || has_ordinal(self.u, module_class, linked) {
            return Vec::new();
        }
        let site = MirrorSite { owner: module_class, pre: None, companion: true };
        match why_not_sum(self, linked, site) {
            Ok(Why::Generic) => self.mirror_children(linked).unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}

/// Whether object class `module_class` has or inherits a concrete `ordinal` that is not synthesized
/// and takes a value of sealed class `sealed`, which it keeps instead of a synthesized one (dotty's
/// `existingDef`).
fn has_ordinal(u: &mut Universe, module_class: SymbolId, sealed: SymbolId) -> bool {
    let this = u.this_type(module_class);
    let bases = u.linearization(module_class);
    let ordinals: Vec<SymbolId> = bases.into_iter().flat_map(|b| u.decls_named(b, nme::ORDINAL)).collect();
    ordinals.into_iter().any(|m| {
        let concrete = match u.symbol(m).tree.is_some() {
            true => u.body(m).is_some(),
            false => !u.is_deferred(m),
        };
        let info = u.member_info(this, m);
        let params = u.param_clauses(info);
        let [(_, ps)] = params.as_slice() else { return false };
        let written = !u.symbol(m).flags.has(SYNTHETIC);
        concrete
            && written
            && u.symbol(m).kind == Kind::Def
            && ps.len() == 1
            && u.class_symbol(ps[0]) == Some(sealed)
    })
}

/// Whether `p` refers to an object whose class is not `owner`, or is the `this` of a subclass of
/// class `owner`, which it inherits from.
fn is_inheriting_module(u: &mut Universe, p: TypeId, owner: Option<SymbolId>) -> bool {
    match *u.ty(p) {
        Type::Sym(_, s) => u.module_class(s) != owner,
        Type::This(c) => match (u.class_symbol(c), owner) {
            (Some(c), Some(o)) => c != o && u.is_class(o) && u.derives_from(c, o),
            _ => false,
        },
        _ => false,
    }
}

/// Whether prefix `p` is a package or the `this` of a class, under which the children's types are
/// their own references.
fn is_plain_prefix(u: &mut Universe, p: TypeId) -> bool {
    match *u.ty(p) {
        Type::Package(_) | Type::PackageName(_) | Type::This(_) | Type::NoPrefix => true,
        Type::Sym(p, s) => u.is_module(s) && p.is_none_or(|p| is_plain_prefix(u, p)),
        _ => u.package_of(p).is_some(),
    }
}
