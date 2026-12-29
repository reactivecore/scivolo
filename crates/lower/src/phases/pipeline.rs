//! The order the phases run in over a unit.

use super::walk::{class_defs, retain_in_tree, retain_outside, sort_in_tree};
use super::*;
use crate::{Lower, Result};
use syntax::diag::Phase;
use typer::tpd::TNodeId;

pub fn run(l: &mut Lower, root: TNodeId) -> Result<()> {
    let unit_owner = l.tpd.sym(root).or_else(|| l.u.package("")).expect("the unit's package");
    quote_patterns::transform(l.at("quote_patterns", root), root, unit_owner)?;
    pickle_quotes::transform(l.at("pickle_quotes", root), root, unit_owner)?;
    quotes::refuse(l.at("quotes", root), root)?;
    static_members::transform(l.at("static_members", root), root)?;
    refined_trees::transform(l.at("refined_trees", root), root);
    retained_bodies::transform(l.at("retained_bodies", root), root)?;
    drop_for_map::transform(l.at("drop_for_map", root), root)?;
    drop_inlined::transform(l.at("drop_inlined", root), root)?;
    native_interop::transform(l.at("native_interop", root), root);
    var_handle_interop::transform(l.at("var_handle_interop", root), root, unit_owner)?;
    let classes = class_defs(l.tpd, root);
    super_accessors::transform(l.at("super_accessors", root), &classes)?;
    context_results::transform(l.at("context_results", root), root)?;
    l.at("trait_init", root);
    trait_init::find_inits(l, &class_defs(l.tpd, root));
    module_purity::record(l.at("module_purity", root), root);
    beta_reduce::transform(l.at("beta_reduce", root), root, unit_owner)?;
    companion_order::transform(l.at("companion_order", root), root);
    let mut classes = class_defs(l.tpd, root);
    let inits = module_purity::objects_with_inits(l.at("module_purity", root), &classes);
    synthetic::add_all(l.at("synthetic", root), root)?;
    l.u.set_view(tasty::SymbolView::Transforms);
    for &td in &classes {
        if matches!(l.backend, crate::Backend::Native | crate::Backend::Js) {
            enumerations::transform(l.at("enumerations", td), td)?;
        }
        package_objects::transform(l.at("package_objects", td), td);
        first_transform::transform(l.at("first_transform", td), td, &inits);
    }
    for &td in &classes {
        local_singleton_tests::transform(l.at("local_singleton_tests", td), td)?;
    }
    retain_in_tree(l.tpd, root, &mut classes);
    java_enums::transform(l.at("java_enums", root), &classes)?;
    if expand_sams::transform(l.at("expand_sams", root), root)? {
        classes = class_defs(l.tpd, root);
    }
    protected_accessors::transform(l.at("protected_accessors", root), root, &classes)?;
    let moved = extension_methods::transform(l.at("extension_methods", root), &classes)?;
    if !moved.is_empty() {
        sort_in_tree(l.tpd, root, &mut classes);
    }
    uncache_given_aliases::transform(l.at("uncache_given_aliases", root), root);
    param_forwarding::transform(l.at("param_forwarding", root), root, &classes);
    if l.backend == crate::Backend::Js {
        prep_js_interop::explicit_js_classes(l.at("prep_js_interop", root), root)?;
    }
    let deferred = mixin::methods_with_body(l.at("mixin", root), &classes, false);
    let foreign = initializers::foreign_refs(l.at("initializers", root), &classes);
    for &td in &classes {
        uninitialized_defs::transform(l.at("uninitialized_defs", td), td);
        let retained = initializers::transform(l.at("initializers", td), td, &foreign)?;
        getters::transform(l.at("getters", td), td, &retained)?;
    }
    uninitialized_defs::refuse_others(l.at("uninitialized_defs", root), root)?;
    for &td in &classes {
        setter_calls::transform(l.at("setter_calls", td), td)?;
    }
    let mut enclosing = enclosing_stats::Enclosing::default();
    for &td in &classes {
        by_name::transform(l.at("by_name", td), td);
        hoist_super_args::transform(l.at("hoist_super_args", td), root, td, &mut enclosing)?;
        super_self_refs::check(l.at("super_self_refs", td), td)?;
    }
    let in_match_values = patmat::transform(l.at("patmat", root), root, unit_owner, &moved)?;
    retain_in_tree(l.tpd, root, &mut classes);
    for &td in &classes {
        interpolators::transform(l.at("interpolators", td), td)?;
    }
    let placeholders = inline_patterns::transform(l.at("inline_patterns", root), root, unit_owner)?;
    classes.retain(|td| !placeholders.contains(td));
    extension_methods::forwarder_spans(l.at("extension_methods", root), &moved);
    elim_opaque::resolve_equalities(l.at("elim_opaque", root), root)?;
    for &td in &classes {
        local_singleton_tests::transform(l.at("local_singleton_tests", td), td)?;
        captured_vars::transform(l.at("captured_vars", td), td)?;
        getters::record_rhs(l.at("getters", td), td);
    }
    for &td in &classes {
        eta_reduce::transform(l.at("eta_reduce", td), td);
        let l = l.at("non_local_returns", td);
        l.reporting_in(Phase::AfterErasure, |l| non_local_returns::transform(l, td))?;
    }
    let dropped = pure_stats::transform(l.at("pure_stats", root), root);
    retain_outside(l.tpd, &mut classes, dropped);
    local_lazy::transform(l.at("local_lazy", root), root)?;
    l.at("elim_opaque", root).u.elide_opaques(true);
    for &td in &classes {
        explicit_self::transform(l.at("explicit_self", td), td)?;
    }
    explicit_outer::transform(l.at("explicit_outer", root), &classes)?;
    drop_imports::transform(l.at("drop_imports", root), root);
    let erased = erasure::erased_defs::drop(l.at("erased_defs", root), root, &inits)?;
    retain_outside(l.tpd, &mut classes, erased);
    let mut nullables = nullable_fields::collect(l.at("nullable_fields", root), root, unit_owner);
    let tail = l.at("tailrec", root);
    tail.reporting_in(Phase::AfterErasure, |l| tailrec::name_vars(l, root, unit_owner));
    eval_once::renumber(l.at("eval_once", root), root);
    for &td in &classes {
        value_classes::transform(l.at("value_classes", td), td)?;
        specialize::transform(l.at("specialize", td), td)?;
        specialize_applies::transform(l.at("specialize_applies", td), td)?;
        specialize_tuples::transform(l.at("specialize_tuples", td), td, &inits)?;
        repeated::transform(l.at("repeated", td), td)?;
        varargs_forwarders::transform(l.at("varargs_forwarders", td), td)?;
        class_super_accessors::transform(l.at("class_super_accessors", td), td)?;
        resolve_super::transform(l.at("resolve_super", td), td)?;
        function_xxl_forwarders::transform(l.at("function_xxl_forwarders", td), td)?;
        let tuples = l.at("tuple_optimizations", td);
        tuples.reporting_in(Phase::PatternMatcher, |l| tuple_optimizations::transform(l, td));
        let_over_apply::transform(l.at("let_over_apply", td), td);
    }
    let pending = local_classes::transform(l.at("local_classes", root), root, &classes)?;
    lambda_lift::transform(l.at("lambda_lift", root), &classes, pending, &in_match_values)?;
    left_out::hollow(l.at("left_out", root), &mut classes);
    for &td in &classes {
        local_ctors::own_params(l.at("local_ctors", td), td)?;
        erasure::transform(l.at("erasure", td), td)?;
        pure_stats::unit_blocks(l.at("pure_stats", td), td);
        bridges::transform(l.at("bridges", td), td, &deferred)?;
    }
    for &td in &classes {
        erasure::class_parents::transform(l.at("erasure", td), td)?;
    }
    eval_once::renumber(l.at("eval_once", root), root);
    drop_inlined::unmark_calls(l.at("drop_inlined", root));
    array_apply::transform(l.at("array_apply", root), &classes)?;
    for &td in &classes {
        l.at("tailrec", td).reporting_in(Phase::AfterErasure, |l| tailrec::transform(l, td));
        elim_static_this::transform(l.at("elim_static_this", td), td);
        returns::transform(l.at("returns", td), td);
        select_static::transform(l.at("select_static", td), td);
    }
    let (traits, others): (Vec<TNodeId>, Vec<TNodeId>) =
        classes.iter().partition(|&&td| l.tpd.sym(td).is_some_and(|c| l.u.is_trait(c)));
    l.u.set_view(tasty::SymbolView::Mixin);
    for &td in traits.iter().chain(&others) {
        mixin::transform(l.at("mixin", td), td)?;
    }
    for &td in &classes {
        lazy_vals::transform(l.at("lazy_vals", td), td, &mut nullables)?;
    }
    for &td in &classes {
        memoize::transform(l.at("memoize", td), td)?;
    }
    for &td in &classes {
        constructors::transform(l.at("constructors", td), td)?;
    }
    expand_private::transform(l.at("expand_private", root), &classes);
    drop_parent_refinements::transform(l.at("drop_parent_refinements", root), &classes);
    if l.backend == crate::Backend::Js {
        let l = l.at("junit_bootstrappers", root);
        l.reporting_in(Phase::AfterErasure, |l| junit_bootstrappers::transform(l, root))?;
    }
    crate::tree_check::refuse(l.at("tree_check", root), root, unit_owner)
}
