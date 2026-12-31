//! Programs compiled against the TASTy of a library compiled before: tests/jvm/`name`/lib, its
//! user the `.scala` files of tests/jvm/`name`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scivolo(classpath: Option<&Path>, out: &Path, sources: &[PathBuf]) {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    if let Some(classpath) = classpath {
        run.arg("--cp").arg(classpath);
    }
    let run = run.arg("-d").arg(out).args(sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// The `.scala` files of directory `dir`, in name order.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).expect("a test directory");
    let mut files: Vec<PathBuf> = entries.map(|e| e.expect("an entry").path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "scala"));
    files.sort();
    files
}

/// Compiles tests/jvm/`name`/lib/lib.scala, then the `.scala` files of tests/jvm/`name` in one
/// run in name order against its TASTy, runs `main` on `java -Xverify:all` and compares its
/// output with `name`.check.
fn runs_against_tasty(name: &str, main: &str) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tests/jvm").join(name);
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let (lib, user) = (out.join("lib"), out.join("user"));
    scivolo(None, &lib, &[dir.join("lib/lib.scala")]);
    scivolo(Some(&lib), &user, &sources(&dir));

    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", user.display(), lib.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(dir.join(format!("{name}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}

#[test]
fn generic_super_accessors_match_concrete_library_methods() {
    runs_against_tasty("tastysuper", "Main");
}

#[test]
fn classes_read_from_tasty_extend_aliases_of_applied_classes() {
    runs_against_tasty("aliasparents", "Aliasparents");
}

#[test]
fn inherited_type_members_of_lambda_parameters_read_from_tasty_are_avoided() {
    runs_against_tasty("inheritedtypemembers", "inheritedtypemembers");
}

#[test]
fn type_parameters_of_partially_applied_extensions_read_from_tasty_are_instantiated() {
    runs_against_tasty("polyresults", "polyresults");
}

#[test]
fn macros_naming_jdk_classes_javalib_lacks_run() {
    runs_against_tasty("jdkmacros", "Main");
}

#[test]
fn members_of_paths_typed_by_overridden_abstract_types_read_from_tasty_resolve() {
    runs_against_tasty("overriddenbounds", "overriddenbounds");
}

#[test]
fn a_conversion_in_the_scopes_of_both_sides_of_a_view_is_one_candidate() {
    runs_against_tasty("viewscopeonce", "viewscope.Viewscopeonce");
}

#[test]
fn classes_implement_the_parameters_of_traits_read_from_tasty() {
    runs_against_tasty("traitparams", "traitparams");
}

#[test]
fn members_of_unit_aliases_named_by_tasty_types_are_found_before_their_definition() {
    runs_against_tasty("unitaliases", "unitaliases");
}

#[test]
fn jdk_packages_named_only_by_tasty_types_are_entered_for_a_divergence_check() {
    runs_against_tasty("jdkpackages", "jdkpackages");
}

#[test]
fn a_match_on_a_tasty_type_member_completes_its_override_in_a_later_file() {
    runs_against_tasty("latertypemembers", "latertypemembers");
}

#[test]
fn members_inherited_through_an_object_the_unit_recompiles_are_found_before_its_file() {
    runs_against_tasty("recompiledprefix", "recompiledprefix");
}

#[test]
fn a_class_inherits_a_recompiled_class_through_a_tasty_trait() {
    runs_against_tasty("recompiledparent", "recompiledparent");
}

#[test]
fn unions_of_opaque_types_read_from_tasty_have_the_classes_of_their_bounds() {
    runs_against_tasty("opaquevaluejoins", "opaquevaluejoins");
}

#[test]
fn a_recompiled_object_inherits_through_a_tasty_parent_selecting_from_itself() {
    runs_against_tasty("recompiledselfprefix", "q.recompiledselfprefix");
}

/// #695: the pair of `val (a, b) = …` is `$N$` as dotty names it, as an abstract member of the trait
/// and as the local variable of an inlined body; the field and trait setter made of the member
/// are `lib$Dispatching$$$N`. #1497: the class calls the trait's `lib$Lazy$$$N$` for a lazy one, and
/// `lib$Qualified$$renamed` for a private one with a `@targetName`; the pair of a `private[p]` or
/// `protected[p]` pattern is private.
#[test]
fn pattern_definitions_read_from_tasty_keep_the_names_of_their_pairs() {
    runs_against_tasty("patterntraits", "patterntraits");
    let user = root().join("tmp/jvm-test/patterntraits/user");
    let has = |class: &str, name: &str| {
        let utf8 = [&[1, 0, name.len() as u8], name.as_bytes()].concat();
        std::fs::read(user.join(class)).is_ok_and(|bytes| bytes.windows(utf8.len()).any(|w| w == utf8))
    };
    if user.exists() {
        assert!(has("patterntraits$.class", "$3$"));
        assert!(has("Dispatcher.class", "lib$Dispatching$$$2$"));
        assert!(has("Dispatcher.class", "lib$Dispatching$$$2"));
        assert!(has("Dispatcher.class", "lib$Dispatching$_setter_$lib$Dispatching$$$2_$eq"));
    }
}

#[test]
fn aliases_read_from_tasty_applied_to_wildcards_bound_the_members_they_refine() {
    runs_against_tasty("tastywildcards", "tastywildcards");
}

/// #1408: `forever *> recurs(1)`, whose result type names the type member `State` of both, as an
/// argument of a generic method.
#[test]
fn results_naming_type_members_of_arguments_read_from_tasty_infer_type_variables() {
    runs_against_tasty("schedulestates", "schedulestates");
}

#[test]
fn implicits_of_an_object_in_an_object_read_from_tasty_are_candidates_once() {
    runs_against_tasty("nestedscopes", "nestedscopes");
}

#[test]
fn candidates_a_macro_summons_fail_by_an_inline_match_without_a_matching_case() {
    runs_against_tasty("summonedinlines", "summonedinlines");
}

#[test]
fn named_arguments_spliced_into_a_quote_have_the_type_of_the_spliced_tree() {
    runs_against_tasty("namedsplices", "namedsplices");
}

#[test]
fn inline_methods_of_an_object_inside_one_with_opaque_types_see_the_types_they_stand_for() {
    runs_against_tasty("nestedopaques", "nestedopaques");
}

#[test]
fn inline_methods_of_the_companion_of_a_top_level_opaque_type_see_the_type_it_stands_for() {
    runs_against_tasty("companionthisproxies", "companionthisproxies");
}

#[test]
fn transparent_macros_expand_inside_transparent_expansions_of_a_library() {
    runs_against_tasty("transparentmacros", "transparentmacrosMain");
}

#[test]
fn givens_of_opaque_types_are_no_import_suggestions_for_a_mismatch() {
    runs_against_tasty("opaquegivens", "opaquegivens");
}

#[test]
fn overrides_match_members_of_self_types_and_higher_kinded_bounds_read_from_tasty() {
    runs_against_tasty("selftypeoverrides", "Selftypeoverrides");
}

/// The self type `PR` of `trait Builder[PR <: Builder[PR]] { self: PR => }` read from TASTy is
/// decoded once, not again while its bound is seen from `Builder.this`.
#[test]
fn self_types_bounded_by_their_class_read_from_tasty_decode() {
    runs_against_tasty("selfboundtasty", "selfboundtasty");
}

/// #1300: a higher-kinded type member refined as `T { type F[x] <: List[x] }` read from TASTy is
/// bounded by its refinement: `t.F[Int]` erases to `List`, an anonymous class aliasing `F` fits.
#[test]
fn higher_kinded_member_refinements_read_from_tasty_bound_their_member() {
    runs_against_tasty("hkrefinedtasty", "hkrefinedtasty");
}

/// #1011: a member selected on a union read from TASTy, `(Readers.this | Pickle[?])#Reader`, is
/// that of the union's join.
#[test]
fn members_of_unions_read_from_tasty_are_those_of_their_join() {
    runs_against_tasty("unionprefixes", "unionprefixes");
}

#[test]
fn arguments_of_a_type_selected_from_a_path_fit_a_result_read_from_tasty_selecting_it() {
    runs_against_tasty("pathstreams", "Main");
}

#[test]
fn overrides_writing_a_type_member_as_its_package_object_alias_beside_an_object_match() {
    runs_against_tasty("aliasoverrides", "Main");
}

#[test]
fn types_of_package_objects_beside_objects_of_their_name_resolve_in_tasty() {
    runs_against_tasty("packageobjecttypes", "Main");
}

/// Copies of a case class's type lambda over its type parameter refer to their own parameter.
#[test]
fn type_lambdas_with_other_types_substituted_keep_their_parameters() {
    runs_against_tasty("substitutedlambdas", "Substitutedlambdas");
}

#[test]
fn values_have_their_refined_types_of_aliases_read_from_tasty() {
    runs_against_tasty("aliasedrefinements", "Test");
}

#[test]
fn paths_go_through_a_value_both_sides_of_an_intersection_from_tasty_have() {
    runs_against_tasty("jointpaths", "Test");
}

#[test]
fn views_apply_to_types_with_aliases_read_from_tasty_in_an_alias() {
    runs_against_tasty("aliasedviews", "aliasedviews");
}

#[test]
fn values_of_opaque_types_read_from_tasty_compare_as_primitives() {
    runs_against_tasty("opaqueequality", "Test");
}

#[test]
fn classes_derive_type_classes_through_aliases_read_from_tasty() {
    runs_against_tasty("derivesalias", "Test");
}

#[test]
fn static_members_of_a_library_are_members_of_the_companion_class() {
    runs_against_tasty("librarystatics", "Test");
}

#[test]
fn results_on_refined_members_of_library_parameters_are_dealiased() {
    runs_against_tasty("libraryrefinements", "Test");
}

/// The divergence check measures a type lambda read from TASTy whose parameters take parameters
/// (#1174).
#[test]
fn searches_through_higher_kinded_lambdas_read_from_tasty_end() {
    runs_against_tasty("divergentlambdas", "divergentlambdas");
}

/// A local trait method that uses a captured value and overrides a concrete method of a library
/// trait gets one forwarder in the class, also inlined from the library (#1144).
#[test]
fn local_overrides_of_library_trait_methods_get_one_forwarder() {
    runs_against_tasty("librarytopoverride", "librarytopoverride");
}

/// A class mixing in a local trait of an inline method of a library implements the super accessor
/// the trait's TASTy declares (#1264).
#[test]
fn inlined_local_traits_get_their_super_accessors_implemented() {
    runs_against_tasty("inlinedtraitsuper", "inlinedtraitsuper");
}

/// Copies of local traits and abstract classes of an inline method of a library keep their
/// abstract methods, which lambdas implement (#1264).
#[test]
fn lambdas_implement_inlined_local_traits() {
    runs_against_tasty("inlinedlambdas", "inlinedlambdas");
}

/// Lambdas implement library traits whose super accessors and inline methods are no single
/// abstract method (#1271).
#[test]
fn lambdas_implement_library_traits_with_super_accessors() {
    runs_against_tasty("tastysamsuper", "Main");
}

/// A curried library method whose second clause selects a higher-kinded alias refinement of its
/// first parameter, `(t: T1 { type F[x] = List[x] })(x: t.F[Int])`, takes `List[Int]`, also of a
/// value class, by name, of a contravariant alias and nested ten times (#1315).
#[test]
fn clauses_selecting_higher_kinded_alias_refinements_of_tasty_parameters_take_the_alias() {
    runs_against_tasty("dependenthkaliases", "dependenthkaliases");
}

/// Alias refinements of library parameters read from TASTy keep a sibling member through the
/// refinement's `this`, `T3 { type F[x] = Map[x, E] }` and `Box { type L = List[E] }` (#1329),
/// and a wildcard body, `T4 { type F[x] = Map[x, ?] }` (#1328).
#[test]
fn alias_refinements_of_tasty_parameters_keep_siblings_and_wildcards() {
    runs_against_tasty("refinementaliases", "refinementaliases");
}

/// Implicits `private[lib]` in package `org.lib.util` are no candidates outside `org.lib` (#1311).
#[test]
fn implicits_private_to_a_nested_package_are_no_candidates_outside_it() {
    runs_against_tasty("qualifiedprivate", "Qualifiedprivate");
}

/// A class of a block in an inline method or a quote read from TASTy has no companion for an
/// implicit search in the expansion, as with dotty; the classes of the arguments keep theirs (#1360).
#[test]
fn classes_of_library_blocks_have_no_companions_in_their_expansions() {
    runs_against_tasty("libraryblocks", "libraryblocks");
}

/// The library's result types select type members of parameters, for which givens are searched
/// (#1436).
#[test]
fn givens_for_type_members_of_arguments_read_from_tasty_are_those_of_dotty() {
    runs_against_tasty("librarymembergivens", "librarymembergivens");
}

/// The class parameters stand for type lambdas over aliases of classes (#1437).
#[test]
fn aliases_in_type_lambdas_read_from_tasty_take_wildcards() {
    runs_against_tasty("aliaslambdas", "aliaslambdas");
}
