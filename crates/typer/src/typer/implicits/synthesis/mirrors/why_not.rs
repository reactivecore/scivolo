// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//! Why a class has no product or sum mirror (dotty's `whyNotGenericProduct`,
//! `whyNotGenericSum`), in the words of dotty's message.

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

/// Where a mirror is made: the owner of the code, the prefix the sealed class is selected from,
/// and whether the sealed class's companion serves as its sum mirror.
#[derive(Clone, Copy)]
pub struct MirrorSite {
    pub owner: SymbolId,
    pub pre: Option<TypeId>,
    pub companion: bool,
}

/// Determines why case class `c` has no product mirror made in code owned by `owner` (dotty's
/// `whyNotGenericProduct`).
pub fn why_not_product(t: &mut Typer<'_>, c: SymbolId, owner: SymbolId) -> Why {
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
    } else if product_companion(t.u, c).is_none() && !can_access_constructor(t, c, owner) {
        format!("the constructor of {} is inaccessible from the calling scope.", described(t, c))
    } else {
        return Why::Generic;
    };
    Why::Not(reason)
}

/// Determines why sealed class `s` has no sum mirror at `site` (dotty's `whyNotGenericSum`): it
/// has children, none anonymous or `s` itself (the child the library names for an anonymous or
/// local subclass), each an object or a class with a mirror, and each visible from the site's
/// owner or through its prefix unless the companion serves as the mirror. Mirror synthesis asks
/// for a summon; the forward reference check for the `ordinal` of a companion object, as dotty's
/// `SyntheticMembers` does with `isGenericSum(NoType)`.
pub fn why_not_sum(t: &mut Typer<'_>, s: SymbolId, site: MirrorSite) -> Result<Why, Refusal> {
    let flags = t.u.symbol(s).flags;
    if !flags.has(SEALED) || t.is_unsealed_java_enum(s)? {
        let kind = if t.u.is_trait(s) { "trait" } else { "class" };
        return Ok(Why::Not(format!("it is not a sealed {kind}")));
    }
    if !(flags.has(ABSTRACT) || t.u.is_trait(s)) {
        return Ok(Why::Not("it is not an abstract class".to_owned()));
    }
    let children = t.mirror_children(s)?;
    if children.is_empty() {
        return Ok(Why::Not("it does not have subclasses".to_owned()));
    }
    let scope = owner_scope(t.u, site.pre);
    for c in children {
        if c == s || t.u.symbol(c).name.starts_with(nme::ANON_CLASS) {
            return Ok(Why::Not("it has anonymous or inaccessible subclasses".to_owned()));
        }
        let owner = t.u.symbol(c).owner.ok_or(Refusal::gap("sealed child without owner"))?;
        if !sealed::visible_to_parent(t.u, s, owner) {
            let (child, parent) = (described(t, c), described(t, s));
            return Ok(Why::Not(format!("its child {child} is not accessible to its parent {parent}")));
        }
        if !site.companion && !is_visible_to_scope(t.u, owner, site.owner, &scope) {
            return Ok(Why::Unworded);
        }
        if !t.u.is_class(c) {
            continue;
        }
        let why = match why_not_product(t, c, site.owner) {
            Why::Not(_) if t.u.symbol(c).flags.has(SEALED) => match why_not_sum(t, c, site)? {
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

/// Whether the primary constructor of `c` is accessible in code owned by `owner` for an anonymous
/// mirror (dotty's `canAccessCtor`).
fn can_access_constructor(t: &mut Typer<'_>, c: SymbolId, owner: SymbolId) -> bool {
    let Some(&ctor) = t.u.decls_named(c, nme::CONSTRUCTOR).first() else { return true };
    let flags = t.u.symbol(ctor).flags;
    let owners: Vec<SymbolId> = std::iter::successors(Some(owner), |&o| t.u.symbol(o).owner).collect();
    let sub = owners.iter().any(|&o| t.u.is_class(o) && t.u.derives_from(o, c));
    let within = t.syms.private_within.get(&ctor).is_none_or(|w| owners.contains(w));
    (!(flags.has(PRIVATE) || flags.has(PROTECTED)) || sub) && within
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
