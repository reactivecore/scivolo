//! The order the phases run in over a unit.

use super::walk::{class_defs, retain_in_tree, retain_outside, sort_in_tree};
use super::*;
use crate::{Lower, Result};
use typer::tpd::TNodeId;

pub fn run(l: &mut Lower, root: TNodeId) -> Result<()> {
    let unit_owner = l.tpd.sym(root).or_else(|| l.u.package("")).expect("the unit's package");
    quote_patterns::transform(l, root, unit_owner)?;
    pickle_quotes::transform(l, root, unit_owner)?;
    quotes::refuse(l, root)?;
    static_members::transform(l, root)?;
    refined_trees::transform(l, root);
    retained_bodies::transform(l, root)?;
    drop_for_map::transform(l, root)?;
    drop_inlined::transform(l, root)?;
    native_interop::transform(l, root);
    var_handle_interop::transform(l, root, unit_owner)?;
    context_results::transform(l, root)?;
    trait_init::find_inits(l, &class_defs(l.tpd, root));
    module_purity::record(l, root);
    beta_reduce::transform(l, root, unit_owner)?;
    companion_order::transform(l, root);
    let mut classes = class_defs(l.tpd, root);
    let inits = module_purity::objects_with_inits(l, &classes);
    super_accessors::transform(l, &classes)?;
    synthetic::add_all(l, root)?;
    l.u.set_view(tasty::SymbolView::Transforms);
    for &td in &classes {
        if matches!(l.backend, crate::Backend::Native | crate::Backend::Js) {
            enumerations::transform(l, td)?;
        }
        package_objects::transform(l, td);
        first_transform::transform(l, td, &inits);
    }
    for &td in &classes {
        local_singleton_tests::transform(l, td)?;
    }
    retain_in_tree(l.tpd, root, &mut classes);
    java_enums::transform(l, &classes)?;
    if expand_sams::transform(l, root)? {
        classes = class_defs(l.tpd, root);
    }
    protected_accessors::transform(l, root, &classes)?;
    let moved = extension_methods::transform(l, &classes)?;
    if !moved.is_empty() {
        sort_in_tree(l.tpd, root, &mut classes);
    }
    uncache_given_aliases::transform(l, root);
    param_forwarding::transform(l, root, &classes);
    if l.backend == crate::Backend::Js {
        prep_js_interop::explicit_js_classes(l, root)?;
    }
    let deferred = mixin::methods_with_body(l, &classes, false);
    let foreign = initializers::foreign_refs(l, &classes);
    for &td in &classes {
        uninitialized_defs::transform(l, td);
        let retained = initializers::transform(l, td, &foreign)?;
        getters::transform(l, td, &retained)?;
    }
    uninitialized_defs::refuse_others(l, root)?;
    for &td in &classes {
        setter_calls::transform(l, td)?;
    }
    let mut enclosing = enclosing_stats::Enclosing::default();
    for &td in &classes {
        by_name::transform(l, td);
        hoist_super_args::transform(l, root, td, &mut enclosing)?;
        super_self_refs::check(l, td)?;
    }
    let in_match_values = patmat::transform(l, root, unit_owner, &moved)?;
    retain_in_tree(l.tpd, root, &mut classes);
    for &td in &classes {
        interpolators::transform(l, td)?;
    }
    let placeholders = inline_patterns::transform(l, root, unit_owner)?;
    classes.retain(|td| !placeholders.contains(td));
    extension_methods::forwarder_spans(l, &moved);
    for &td in &classes {
        local_singleton_tests::transform(l, td)?;
        captured_vars::transform(l, td)?;
        getters::record_rhs(l, td);
    }
    for &td in &classes {
        eta_reduce::transform(l, td);
        non_local_returns::transform(l, td)?;
    }
    let dropped = pure_stats::transform(l, root);
    retain_outside(l.tpd, &mut classes, dropped);
    local_lazy::transform(l, root)?;
    elim_opaque::transform(l, root)?;
    for &td in &classes {
        explicit_self::transform(l, td)?;
    }
    explicit_outer::transform(l, &classes)?;
    drop_imports::transform(l, root);
    let erased = erasure::erased_defs::drop(l, root, &inits)?;
    retain_outside(l.tpd, &mut classes, erased);
    let mut nullables = nullable_fields::collect(l, root, unit_owner);
    tailrec::name_vars(l, root, unit_owner);
    eval_once::renumber(l, root);
    for &td in &classes {
        value_classes::transform(l, td)?;
        specialize::transform(l, td)?;
        specialize_applies::transform(l, td)?;
        specialize_tuples::transform(l, td, &inits)?;
        repeated::transform(l, td)?;
        varargs_forwarders::transform(l, td)?;
        class_super_accessors::transform(l, td)?;
        resolve_super::transform(l, td)?;
        function_xxl_forwarders::transform(l, td)?;
        tuple_optimizations::transform(l, td);
        let_over_apply::transform(l, td);
    }
    let pending = local_classes::transform(l, root, &classes)?;
    lambda_lift::transform(l, &classes, pending, &in_match_values)?;
    for &td in &classes {
        local_ctors::own_params(l, td)?;
        erasure::transform(l, td)?;
        pure_stats::unit_blocks(l, td);
        bridges::transform(l, td, &deferred)?;
    }
    for &td in &classes {
        erasure::class_parents::transform(l, td)?;
    }
    eval_once::renumber(l, root);
    drop_inlined::unmark_calls(l);
    array_apply::transform(l, &classes)?;
    for &td in &classes {
        tailrec::transform(l, td);
        elim_static_this::transform(l, td);
        returns::transform(l, td);
        select_static::transform(l, td);
    }
    let (traits, others): (Vec<TNodeId>, Vec<TNodeId>) =
        classes.iter().partition(|&&td| l.tpd.sym(td).is_some_and(|c| l.u.is_trait(c)));
    l.u.set_view(tasty::SymbolView::Mixin);
    for &td in traits.iter().chain(&others) {
        mixin::transform(l, td)?;
    }
    for &td in &classes {
        lazy_vals::transform(l, td, &mut nullables)?;
    }
    for &td in &classes {
        memoize::transform(l, td)?;
    }
    for &td in &classes {
        constructors::transform(l, td)?;
    }
    expand_private::transform(l, &classes);
    drop_parent_refinements::transform(l, &classes);
    if l.backend == crate::Backend::Js {
        junit_bootstrappers::transform(l, root)?;
    }
    crate::tree_check::refuse(l, root, unit_owner)
}
