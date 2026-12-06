// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//! Why a class has no product or sum mirror (dotty's `whyNotGenericProduct`,
//! `whyNotGenericSum`), in the words of dotty's message.

use super::MirrorSynthesis;
use super::child_prefixes::{is_visible_to_scope, owner_scope};
use super::product::product_companion;
use crate::sealed;
use crate::typer::{Refusal, Typer};
use names::nme;
use tasty::tags::{ABSTRACT, CASE, PRIVATE, PROTECTED, SEALED};
use tasty::{SymbolId, TypeId};

/// Whether a class has a mirror, and why not.
pub enum Why {
    Generic,
    Not(String),
    /// Not, for a reason dotty words with a symbol we do not show: a child not visible from the
    /// call site.
    Unworded,
}

impl Why {
    pub fn is_generic(&self) -> bool {
        matches!(self, Why::Generic)
    }
}

impl MirrorSynthesis {
    /// Why case class `c` has no product mirror here (dotty's `whyNotGenericProduct`).
    pub fn why_not_product(self, t: &mut Typer<'_>, c: SymbolId) -> Why {
        t.complete(c);
        if let Some(&ctor) = t.u.decls_named(c, nme::CONSTRUCTOR).first() {
            t.complete(ctor);
        }
        let flags = t.u.symbol(c).flags;
        let reason = if !flags.has(CASE) {
            "it is not a case class".to_owned()
        } else if flags.has(ABSTRACT) {
            "it is an abstract class".to_owned()
        } else if sealed::param_lists(t.u, c) != 1 {
            "it takes more than one parameter list".to_owned()
        } else if t.is_derived_value_class(c) {
            "it is a value class".to_owned()
        } else if product_companion(t.u, c).is_none() && !self.can_access_constructor(t, c) {
            format!("the constructor of {} is inaccessible from the calling scope.", described(t, c))
        } else {
            return Why::Generic;
        };
        Why::Not(reason)
    }

    /// Why sealed class `s`, selected from prefix `pre`, has no sum mirror here (dotty's
    /// `whyNotGenericSum`): it has children, none anonymous or `s` itself (the child the library
    /// names for an anonymous or local subclass), each an object or a class with a mirror, and
    /// each visible from here or through `pre` unless its companion serves as the mirror
    /// (`companion`).
    pub fn why_not_sum(
        self,
        t: &mut Typer<'_>,
        s: SymbolId,
        companion: bool,
        pre: Option<TypeId>,
    ) -> Result<Why, Refusal> {
        let flags = t.u.symbol(s).flags;
        if !flags.has(SEALED) {
            let kind = if t.u.is_trait(s) { "trait" } else { "class" };
            return Ok(Why::Not(format!("it is not a sealed {kind}")));
        }
        if !(flags.has(ABSTRACT) || t.u.is_trait(s)) {
            return Ok(Why::Not("it is not an abstract class".to_owned()));
        }
        let children = t.sealed_children(s)?;
        if children.is_empty() {
            return Ok(Why::Not("it does not have subclasses".to_owned()));
        }
        let scope = owner_scope(t.u, pre);
        for c in children {
            if c == s || t.u.symbol(c).name.starts_with(nme::ANON_CLASS) {
                return Ok(Why::Not("it has anonymous or inaccessible subclasses".to_owned()));
            }
            let owner = t.u.symbol(c).owner.ok_or(Refusal::gap("sealed child without owner"))?;
            if !sealed::visible_to_parent(t.u, s, owner) {
                let (child, parent) = (described(t, c), described(t, s));
                return Ok(Why::Not(format!("its child {child} is not accessible to its parent {parent}")));
            }
            if !companion && !is_visible_to_scope(t.u, owner, self.ctx.owner, &scope) {
                return Ok(Why::Unworded);
            }
            if !t.u.is_class(c) {
                continue;
            }
            let why = match self.why_not_product(t, c) {
                Why::Not(_) if t.u.symbol(c).flags.has(SEALED) => match self
                    .why_not_sum(t, c, companion, pre)?
                {
                    Why::Not(r) => {
                        Why::Not(format!("its child {} is not a generic sum because {r}", described(t, c)))
                    }
                    other => other,
                },
                Why::Not(r) => {
                    Why::Not(format!("its child {} is not a generic product because {r}", described(t, c)))
                }
                other => other,
            };
            if !why.is_generic() {
                return Ok(why);
            }
        }
        Ok(Why::Generic)
    }

    /// Whether the primary constructor of `c` is accessible here for an anonymous mirror (dotty's
    /// `canAccessCtor`).
    fn can_access_constructor(self, t: &mut Typer<'_>, c: SymbolId) -> bool {
        let Some(&ctor) = t.u.decls_named(c, nme::CONSTRUCTOR).first() else { return true };
        let flags = t.u.symbol(ctor).flags;
        let owners: Vec<SymbolId> =
            std::iter::successors(Some(self.ctx.owner), |&o| t.u.symbol(o).owner).collect();
        let sub = owners.iter().any(|&o| t.u.is_class(o) && t.u.derives_from(o, c));
        let within = t.syms.private_within.get(&ctor).is_none_or(|w| owners.contains(w));
        (!(flags.has(PRIVATE) || flags.has(PROTECTED)) || sub) && within
    }
}

/// Class or object `c` as dotty's message shows it: `class Foo`, `trait Foo`, `object Foo`.
pub fn described(t: &mut Typer<'_>, c: SymbolId) -> String {
    let name = t.u.symbol(c).name.clone();
    match tasty::module_name(&name).filter(|_| t.u.is_module_class(c)) {
        Some(name) => format!("object {name}"),
        None if t.u.is_module(c) => format!("object {name}"),
        None if t.u.is_trait(c) => format!("trait {name}"),
        None => format!("class {name}"),
    }
}
