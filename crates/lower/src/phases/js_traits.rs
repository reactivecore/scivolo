//! The traits extending `js.Any` that a class mixes in on Scala.js.

use super::function_classes::erased_linearization;
use super::getters::is_setter;
use crate::{Backend, Known, Lower};
use names::name_kinds::TRAIT_SETTER_SEPARATOR;
use tasty::SymbolId;

/// Whether trait `t` is a JS trait on Scala.js: it has no initialization, and its members with a
/// body, `js.undefined` ones, are not mixed in (dotty's `NoInits` of JS traits and `JSOptional`
/// members, which the back end leaves out).
pub fn is_js_trait(l: &mut Lower, t: SymbolId) -> bool {
    l.backend == Backend::Js
        && l.u.is_trait(t)
        && l.u.linearization(t).iter().any(|&b| l.is_known(b, Known::JsAny))
}

/// Whether class `class` mixes in a `val` with a body of a JS trait, whose mixed-in trait setter
/// makes dotty's `Memoize` add `releaseFence()` to the constructor.
pub fn mixes_in_js_trait_val(l: &mut Lower, class: SymbolId) -> bool {
    if l.backend != Backend::Js || l.u.is_trait(class) {
        return false;
    }
    let mut traits: Vec<SymbolId> = erased_linearization(l, class)[1..].to_vec();
    traits.retain(|&t| is_js_trait(l, t));
    traits.into_iter().any(|t| {
        let decls = l.u.decls(t).unwrap_or_default();
        decls.into_iter().any(|s| is_setter(l, s) && l.u.symbol(s).name.contains(TRAIT_SETTER_SEPARATOR))
    })
}
