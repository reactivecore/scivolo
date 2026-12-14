//! The traits extending `js.Any` that a class mixes in on Scala.js.

use super::accessor_names::{derivable_name, setter_getter_name};
use super::getters::is_setter;
use super::mixin::directly_inherited_traits;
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

/// Lists the getters of the `val`s with a body of the JS traits class `class` mixes in, not
/// those of its superclass: dotty's `Mixin` adds their trait setters to the class, and `Memoize`
/// makes each store in the class's field of its name, mutable then, and add `releaseFence()`.
pub fn mixed_in_js_trait_vals(l: &mut Lower, class: SymbolId) -> Vec<SymbolId> {
    if l.backend != Backend::Js || l.u.is_trait(class) {
        return Vec::new();
    }
    let mut traits = directly_inherited_traits(l, class);
    traits.retain(|&t| is_js_trait(l, t));
    let mut getters = Vec::new();
    for t in traits {
        for s in l.u.decls(t).unwrap_or_default() {
            let name = l.u.symbol(s).name.clone();
            if !is_setter(l, s) || !name.contains(TRAIT_SETTER_SEPARATOR) {
                continue;
            }
            let named = |l: &Lower, g| derivable_name(&l.u.symbol(g).name) == setter_getter_name(&name);
            let decls = l.u.decls(t).unwrap_or_default();
            getters.extend(decls.into_iter().find(|&g| named(l, g) && !is_setter(l, g)));
        }
    }
    getters
}
