use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scivolo-jvm command compiling part of Scala's library, the rest from its published jar.
fn scalalib_part() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.args(["--scalalib", "--cp"]).arg(libs::scala_library().expect("Scala's library"));
    command
}

/// Runs scivolo-jvm on `source` into tmp/jvm-test/`name`.
fn compile(name: &str, source: &Path) -> (PathBuf, Output) {
    compile_all(name, &[source.to_owned()])
}

/// Runs scivolo-jvm on `sources` together into tmp/jvm-test/`name`.
fn compile_all(name: &str, sources: &[PathBuf]) -> (PathBuf, Output) {
    compile_against(name, sources, Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")))
}

/// Runs scivolo-jvm `command` on `sources` together into tmp/jvm-test/`name`.
fn compile_against(name: &str, sources: &[PathBuf], mut command: Command) -> (PathBuf, Output) {
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let run = command.arg("-d").arg(&out).args(sources).output();
    (out, run.expect("running scivolo-jvm"))
}

/// A scivolo-jvm command that finds no library jar but those copied from `jars` into
/// tmp/jvm-test/`name`-libs.
fn only_with(name: &str, jars: &[PathBuf]) -> Command {
    let libs = root().join(format!("tmp/jvm-test/{name}-libs"));
    let _ = std::fs::remove_dir_all(&libs);
    std::fs::create_dir_all(&libs).expect("the libs directory");
    for jar in jars {
        std::fs::copy(jar, libs.join(jar.file_name().expect("a file name"))).expect("copying a jar");
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.env("SCIVOLO_LIBS", &libs).env("COURSIER_CACHE", &libs).env("HOME", &libs);
    command
}

/// Compiles the `.scala` files of tests/jvm/`name` in one run and runs it on `java -Xverify:all`
/// in the en-US locale when that is on the PATH.
fn runs_on_the_jvm(name: &str, main: &str) {
    runs_compiled_by(name, main, Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")));
}

/// Compiles tests/jvm/`name` with scivolo-jvm `command` and runs it as `runs_on_the_jvm` does.
fn runs_compiled_by(name: &str, main: &str, command: Command) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tests/jvm").join(name);
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("a test directory")
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    sources.sort();
    let (out, compiled) = compile_against(name, &sources, command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let locale = ["-Duser.language=en", "-Duser.country=US"];
    let run = Command::new("java")
        .args(["-Xverify:all"])
        .args(locale)
        .args(["-cp", &classpath, main])
        .output()
        .expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(dir.join(format!("{name}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}

#[test]
fn hello_runs_on_the_jvm() {
    runs_on_the_jvm("hello", "Hello");
}

#[test]
fn programs_compile_without_scala_native_jars() {
    let command = only_with("withoutnativelib", &[libs::scala_library().expect("Scala's library")]);
    runs_compiled_by("withoutnativelib", "withoutnativelib", command);
}

#[test]
fn objects_monitor_methods_are_final() {
    for (name, member) in [("overridewait", "wait"), ("overridenotify", "notifyAll")] {
        let code = format!("class Lock:\n  override def {member}(): Unit = ()\n");
        let sources = written(&format!("{name}-src"), &[("lock.scala", &code)]);
        let (_, run) = compile(name, &sources[0]);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success() && stderr.contains("override of a final member"), "{stderr}");
    }
}

/// Whether the TASTy of `def f(x: <param>) = i(x.getClass)`, its `Class[?]` converted by a given
/// `Show[Class[?]]` under `-Yexplicit-nulls`, names `<FromJavaObject>`.
fn captured_class_names_from_java_object(name: &str, param: &str) -> bool {
    let code = format!(
        "//> using options -Yexplicit-nulls\nimport scala.language.implicitConversions\n\
         object Fmt:\n  opaque type Shown = Any\n  trait Show[-T]:\n    def show(x: T): Shown\n  \
         given toShown[T](using s: Show[T]): Conversion[T, Shown] = s.show(_)\n  \
         given Show[Class[?]] = x => x.getName\n  def i(args: Shown*): String = args.mkString\n\
         class Tree\nimport Fmt.{{*, given}}\nobject Cls:\n  def f(x: {param}): String = i(x.getClass)\n"
    );
    let sources = written(&format!("{name}-src"), &[("cls.scala", &code)]);
    let (out, compiled) = compile(name, &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let tasty = std::fs::read(out.join("Cls.tasty")).expect("Cls.tasty");
    let bound = b"<FromJavaObject>";
    tasty.windows(bound.len()).any(|w| w == bound)
}

#[test]
fn captured_wildcards_of_class_file_classes_drop_object_bounds_they_conform_to() {
    assert!(
        !captured_class_names_from_java_object("capturedtree", "Tree"),
        "TypeBox[Nothing, Tree & <FromJavaObject>]"
    );
}

#[test]
fn captured_wildcards_of_class_file_classes_take_object_bounds_over_any() {
    assert!(captured_class_names_from_java_object("capturedany", "Any"), "TypeBox[Nothing, Any]");
}

#[test]
fn operands_ascribed_to_nothing_throw_on_the_jvm() {
    runs_on_the_jvm("deadoperands", "deadoperands");
}

#[test]
fn searches_in_this_calls_of_local_classes_skip_their_members() {
    runs_on_the_jvm("thiscallsearch", "Test");
}

#[test]
fn inline_methods_returning_match_aliases_do_not_constrain_type_variables() {
    runs_on_the_jvm("inlinematchalias", "Test");
}

#[test]
fn array_spreads_of_named_arguments_beside_defaults_stay_arrays() {
    runs_on_the_jvm("namedarrayspread", "Test");
}

#[test]
fn wildcard_imports_being_typed_are_skipped() {
    runs_on_the_jvm("completingimport", "completingimport.Test");
}

#[test]
fn parents_completed_under_an_import_being_typed_keep_their_types() {
    runs_on_the_jvm("completingparent", "Test");
}

#[test]
fn legacy_match_types_keep_the_outer_constraint_frozen() {
    runs_on_the_jvm("legacymatchvars", "Test");
}

#[test]
fn partial_applications_take_apply_under_scala_3_3() {
    runs_on_the_jvm("partialapply", "Test");
}

#[test]
fn context_function_results_called_with_named_arguments_take_the_context_arguments() {
    runs_on_the_jvm("contextnamedargs", "Test");
}

#[test]
fn lambdas_in_local_objects_using_inherited_members_take_this() {
    runs_on_the_jvm("localobjectlambda", "Test");
}

#[test]
fn blocks_selecting_structural_members_of_local_selectables_run() {
    runs_on_the_jvm("selectableblock", "Test");
}

#[test]
fn assignments_of_static_vars_through_values_run_on_the_jvm() {
    runs_on_the_jvm("staticassign", "Staticassign");
}

#[test]
fn arrays_of_applied_higher_kinded_parameters_run_on_the_jvm() {
    runs_on_the_jvm("hkarrays", "Test");
}

#[test]
fn new_arrays_of_applied_higher_kinded_parameters_take_their_class_tags() {
    runs_on_the_jvm("hkarraynew", "Test");
}

#[test]
fn type_check_errors_list_the_parser_and_typer_errors() {
    runs_on_the_jvm("typecheckerrors", "Test");
}

#[test]
fn a_new_array_of_an_applied_higher_kinded_parameter_without_a_class_tag_is_refused() {
    let code = "object Hknotag:\n  def make[F[_]](n: Int): Array[F[Int]] = new Array[F[Int]](n)\n";
    refuses("hknotag", code, "new Array of an element erased to Object without a ClassTag in scope");
}

#[test]
fn package_object_implicits_initialize_their_objects_on_the_jvm() {
    runs_on_the_jvm("pkginit", "Pkginit");
}

#[test]
fn static_methods_beside_instance_methods_of_their_names_run_on_the_jvm() {
    runs_on_the_jvm("staticforwarders", "Staticforwarders");
}

#[test]
fn enum_case_applies_win_over_methods_of_the_enum_companion() {
    runs_on_the_jvm("enumcaseoverload", "enumcaseoverload");
}

#[test]
fn parameterless_javalib_methods_take_the_jdk_empty_clause() {
    runs_on_the_jvm("jdknullary", "jdknullary");
}

#[test]
fn jdk_overloads_javalib_lacks_stand_beside_its_own() {
    runs_on_the_jvm("jdkjarctors", "jdkjarctors");
}

#[test]
fn overloads_narrow_by_shapes_of_named_function_arguments() {
    runs_on_the_jvm("namedshapes", "namedshapes");
}

#[test]
fn inserted_applies_skip_inaccessible_alternatives() {
    runs_on_the_jvm("privatecaseapply", "privatecaseapply");
}

#[test]
fn methods_imported_through_equivalent_paths_are_one_reference() {
    runs_on_the_jvm("importpaths", "top.dotc.importpaths");
}

#[test]
fn imported_jdk_classes_shadow_scala_aliases_as_constructor_proxies() {
    runs_on_the_jvm("jdkproxies", "jdkproxies");
}

#[test]
fn abstract_types_overridden_by_aliases_are_implemented_through_them() {
    runs_on_the_jvm("aliasimplements", "aliasimplements");
}

#[test]
fn overrides_of_jdk_generic_array_methods_match_their_object_bound() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "class Coll[E] extends java.util.AbstractCollection[E]:\n  \
                def iterator(): java.util.Iterator[E] = null\n  def size(): Int = 0\n  \
                override def toArray[T](a: Array[T]): Array[T] = a\n";
    refuses("jdkarrayoverride", code, "member overriding nothing");
    runs_on_the_jvm("jdkgenericarrays", "jdkgenericarrays");
}

#[test]
fn methods_whose_type_parameter_bounds_erase_differently_seen_from_the_site_overload() {
    runs_on_the_jvm("boundedoverloads", "boundedoverloads");
}

#[test]
fn inline_expansions_skip_constructor_parameters_of_subclasses() {
    runs_on_the_jvm("inlineprivateparams", "inlineprivateparams");
}

#[test]
fn an_imported_jdk_class_beside_an_outer_definition_of_its_name_is_ambiguous() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object Outer:\n  object StringBuilder:\n    def apply(s: String): String = \"outer\"\n  \
                object Inner:\n    import java.lang.StringBuilder\n    def run = StringBuilder(\"a\")\n";
    refuses("jdkproxyouter", code, "ambiguous reference");
}

/// The implementation of the super accessor of `scala.collection.mutable.Cloneable`, read from
/// the standard library's TASTy, is `ACC_SYNTHETIC`, as dotty's.
#[test]
fn super_accessors_of_standard_library_traits_are_synthetic() {
    let code = "class Clones extends scala.collection.mutable.Cloneable[Clones]\n";
    let sources = written("libsuper-src", &[("libsuper.scala", code)]);
    let (out, compiled) = compile("libsuper", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = classfile::read(&std::fs::read(out.join("Clones.class")).expect("Clones.class")).unwrap();
    let accessor = class.methods.iter().find(|m| m.name == "scala$collection$mutable$Cloneable$$super$clone");
    assert_eq!(
        accessor.expect("the super accessor").access,
        classfile::ACC_PUBLIC | classfile::ACC_SYNTHETIC
    );
}

#[test]
fn switches_on_binders_of_char_alternatives_run_on_the_jvm() {
    runs_on_the_jvm("charalternatives", "charalternatives");
}

#[test]
fn overriding_results_use_the_bounds_of_their_type_parameters() {
    runs_on_the_jvm("boundedoverrides", "boundedoverrides");
}

#[test]
fn constructor_proxies_pass_over_aliases_of_their_names() {
    runs_on_the_jvm("aliasshadowedproxies", "aliasshadowedproxies");
}

#[test]
fn inline_accessors_of_by_name_parameters_return_their_values() {
    runs_on_the_jvm("bynameaccessors", "bynameaccessors");
}

#[test]
fn anonymous_class_parents_take_type_arguments_from_the_expected_type() {
    runs_on_the_jvm("anonparentargs", "anonparentargs");
}

#[test]
fn anonymous_mirrors_of_inline_bodies_run_on_the_jvm() {
    runs_on_the_jvm("inlinemirrors", "Inlinemirrors");
}

#[test]
fn bridges_returning_context_functions_over_22_parameters_run_on_the_jvm() {
    runs_on_the_jvm("contextxxl", "Contextxxl");
}

#[test]
fn several_files_run_on_the_jvm() {
    runs_on_the_jvm("units", "Units");
}

#[test]
fn returns_from_methods_of_inherited_result_types_run_on_the_jvm() {
    runs_on_the_jvm("inheritedreturns", "inheritedreturns");
}

#[test]
fn non_public_givens_of_inline_bodies_run_on_the_jvm() {
    runs_on_the_jvm("inlinegivens", "inlinegivens");
}

#[test]
fn shown_arguments_of_parameters_and_union_paths_run_on_the_jvm() {
    runs_on_the_jvm("shownargs", "shownargs");
}

#[test]
fn results_bounded_by_a_union_through_a_variable_keep_necessary_constraints() {
    runs_on_the_jvm("unionclauses", "unionclauses");
}

#[test]
fn applied_type_members_of_one_name_through_one_path_are_the_same() {
    runs_on_the_jvm("thistrees", "thistrees");
}

#[test]
fn members_named_by_refinements_in_type_arguments_are_completed_first() {
    runs_on_the_jvm("refinedargs", "refinedargs");
}

#[test]
fn a_case_class_parameter_capturing_another_parameter_runs_on_the_jvm() {
    runs_on_the_jvm("casecaptures", "casecaptures");
}

#[test]
fn lambdas_in_anonymous_class_constructors_calling_capturing_local_methods_take_the_proxies() {
    runs_on_the_jvm("ctorlambdacaptures", "ctorlambdacaptures");
}

#[test]
fn members_of_later_classes_match_through_their_type_aliases() {
    runs_on_the_jvm("forwardcompare", "forwardcompare");
}

#[test]
fn name_based_extractors_with_a_get_value_bind_their_result() {
    runs_on_the_jvm("valextractor", "valextractor");
}

#[test]
fn value_class_methods_returning_this_type_return_the_underlying_value() {
    runs_on_the_jvm("valthistype", "valthistype");
}

#[test]
fn boxed_value_class_arguments_are_stashed_as_objects_around_tries() {
    runs_on_the_jvm("valtrystash", "valtrystash");
}

#[test]
fn local_methods_of_objects_in_classes_using_this_are_their_methods() {
    runs_on_the_jvm("nestedobjlocals", "nestedobjlocals");
}

#[test]
fn extensions_apply_where_only_a_nullary_member_has_the_name_otherwise() {
    runs_on_the_jvm("extbesidenullary", "extbesidenullary");
}

/// A super accessor through prefix `other.Views` whose capture set names the enclosing
/// `Outer.this`, which dotty writes as `{other}`, is refused.
#[test]
fn a_super_accessor_capturing_an_enclosing_this_through_another_prefix_refused() {
    let source = root().join("tests/jvm/refused/supercaptures.scala");
    let (_, compiled) = compile("supercaptures", &source);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let refusal = "a capture set that refers to other than static definitions";
    assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
}

#[test]
fn a_file_of_a_unit_compiles_as_alone() {
    let dir = root().join("tests/jvm/units");
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("a test directory")
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    sources.sort();
    let (unit, compiled) = compile_all("units-unit", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (alone, compiled) = compile("units-alone", &dir.join("words.scala"));
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let classes = std::fs::read_dir(alone.join("units")).expect("the classes of words.scala");
    for class in classes {
        let name = class.expect("a directory entry").file_name();
        let bytes = |out: &Path| std::fs::read(out.join("units").join(&name)).expect("a class file");
        assert!(bytes(&unit) == bytes(&alone), "{name:?} differs");
    }
}

#[test]
fn boxed_values_cast_to_their_expected_class_run_on_the_jvm() {
    runs_on_the_jvm("boxedcasts", "Boxedcasts");
}

#[test]
fn objects_run_on_the_jvm() {
    runs_on_the_jvm("objects", "Objects");
}

#[test]
fn arith_runs_on_the_jvm() {
    runs_on_the_jvm("arith", "Arith");
}

#[test]
fn loops_run_on_the_jvm() {
    runs_on_the_jvm("loops", "Loops");
}

#[test]
fn frames_run_on_the_jvm() {
    runs_on_the_jvm("frames", "Frames");
}

#[test]
fn classes_run_on_the_jvm() {
    runs_on_the_jvm("classes", "Classes");
}

#[test]
fn traits_run_on_the_jvm() {
    runs_on_the_jvm("traits", "Traits");
}

#[test]
fn inline_vals_run_on_the_jvm() {
    runs_on_the_jvm("inlinevals", "Inlinevals");
}

#[test]
fn members_of_parent_refinements_are_dropped_on_the_jvm() {
    runs_on_the_jvm("parentrefinements", "ParentRefinements");
}

#[test]
fn conversions_for_members_diverge_by_their_prototypes() {
    runs_on_the_jvm("viewdivergence", "ViewDivergence");
}

#[test]
fn inline_arguments_narrowed_to_constants_keep_their_skolems() {
    runs_on_the_jvm("namedtupleinit", "NamedTupleInit");
}

#[test]
fn closures_run_on_the_jvm() {
    runs_on_the_jvm("closures", "Closures");
}

#[test]
fn concatenations_run_on_the_jvm() {
    runs_on_the_jvm("concat", "Concat");
}

#[test]
fn trycatch_runs_on_the_jvm() {
    runs_on_the_jvm("trycatch", "Trycatch");
}

#[test]
fn matches_run_on_the_jvm() {
    runs_on_the_jvm("matches", "Matches");
}

#[test]
fn manylambdas_run_on_the_jvm() {
    runs_on_the_jvm("manylambdas", "Manylambdas");
}

#[test]
fn lazyvals_run_on_the_jvm() {
    runs_on_the_jvm("lazyvals", "Lazyvals");
}

#[test]
fn statics_run_on_the_jvm() {
    runs_on_the_jvm("statics", "Statics");
}

#[test]
fn lambdas_of_static_methods_run_on_the_jvm() {
    let source = root().join("tests/jvm/staticlocals/staticlocals.scala");
    let (out, compiled) = compile("staticlocals-names", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Staticval$.class")).expect("Staticval$.class");
    let name = b"Staticval$$_$_$$anonfun$1";
    assert!(class.windows(name.len()).any(|w| w == name), "dotty's name Staticval$$_$_$$anonfun$1");
    runs_on_the_jvm("staticlocals", "Staticlocals");
}

#[test]
fn javaenums_run_on_the_jvm() {
    runs_on_the_jvm("javaenums", "Javaenums");
}

#[test]
fn jdkstatics_run_on_the_jvm() {
    runs_on_the_jvm("jdkstatics", "Jdkstatics");
}

#[test]
fn jdk_nullary_overloads_against_a_type_variable_run_on_the_jvm() {
    runs_on_the_jvm("jdkoverloads", "Jdkoverloads");
}

#[test]
fn jdk_mixin_forwarders_run_on_the_jvm() {
    runs_on_the_jvm("jdkmixins", "Jdkmixins");
}

#[test]
fn attributes_run_on_the_jvm() {
    runs_on_the_jvm("attributes", "Attributes");
}

#[test]
fn streams_run_on_the_jvm() {
    runs_on_the_jvm("streams", "Streams");
}

#[test]
fn super_accessors_run_on_the_jvm() {
    runs_on_the_jvm("superaccessors", "Superaccessors");
}

#[test]
fn jdk_classes_javalib_lacks_run_on_the_jvm() {
    runs_on_the_jvm("jdkclasses", "Jdkclasses");
}

#[test]
fn classes_implementing_java_annotations_run_on_the_jvm() {
    runs_on_the_jvm("annotationimpls", "Annotationimpls");
}

#[test]
fn named_arguments_of_repeated_methods_run_on_the_jvm() {
    runs_on_the_jvm("namedvarargs", "Namedvarargs");
}

#[test]
fn signature_polymorphic_calls_run_on_the_jvm() {
    runs_on_the_jvm("sigpoly", "Sigpoly");
}

#[test]
fn jdk_members_under_explicit_nulls_run_on_the_jvm() {
    runs_on_the_jvm("explicitnulls", "Explicitnulls");
}

#[test]
fn java_annotations_run_on_the_jvm() {
    runs_on_the_jvm("javaannotations", "Javaannotations");
}

#[test]
fn jumps_over_32_kib_run_on_the_jvm() {
    runs_on_the_jvm("widejumps", "Widejumps");
    let Ok(javap) =
        Command::new("javap").arg("-c").arg(root().join("tmp/jvm-test/widejumps/Widejumps$.class")).output()
    else {
        eprintln!("no javap on the PATH: code size not checked");
        return;
    };
    let code = String::from_utf8_lossy(&javap.stdout);
    let run = code.split("\n\n").find(|m| m.contains(" run(boolean, int);")).expect("the method run");
    let offsets = run.lines().filter_map(|l| l.trim().split_once(':')?.0.parse::<usize>().ok());
    assert!(offsets.max().expect("run's code") > i16::MAX as usize, "run's code is under 32 KiB");
}

#[test]
fn arrays_of_type_members_cast_as_dotty_on_the_jvm() {
    runs_on_the_jvm("memberarrays", "Memberarrays");
}

#[test]
fn arrays_of_overridden_higher_kinded_members_erase_as_dotty_on_the_jvm() {
    runs_on_the_jvm("hkmemberarrays", "Hkmemberarrays");
}

#[test]
fn members_aliased_by_the_class_of_a_prefix_run_as_dotty_on_the_jvm() {
    runs_on_the_jvm("prefixaliases", "Prefixaliases");
}

#[test]
fn private_objects_keep_their_names_on_the_jvm() {
    runs_on_the_jvm("privateobjects", "Privateobjects");
}

#[test]
fn a_macro_call_runs_over_the_macro_classpath() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let jar = root().join("tests/macros/lib/macros.jar");
    let source = root().join("tmp/jvm-test/MacroCall.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "object MacroCall:\n  def main(args: Array[String]) = println(macrolib.Macros.twice(3))\n";
    std::fs::write(&source, code).expect("writing");
    let out = root().join("tmp/jvm-test/macrocall");
    let compile = |macro_cp: &[&Path]| {
        let _ = std::fs::remove_dir_all(&out);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        cmd.arg("--cp").arg(&jar);
        macro_cp.iter().for_each(|p| _ = cmd.arg("--macro-cp").arg(p));
        cmd.arg("-d").arg(&out).arg(&source).output().expect("running scivolo-jvm")
    };
    let compiled = compile(&[&jar]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "MacroCall"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "6\n");
}

#[test]
fn a_macro_call_runs_from_tasty() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tmp/jvm-test/from-tasty").join(std::process::id().to_string());
    let (jar, source, out) = (dir.join("macros-jvm.jar"), dir.join("FromTasty.scala"), dir.join("out"));
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test/from-tasty");
    std::fs::copy(root().join("tests/macros/lib/macros-jvm.jar"), &jar).expect("copying the jar");
    let code = "object FromTasty:\n  def main(args: Array[String]) = println(macrolib.Macros.twice(3))\n";
    std::fs::write(&source, code).expect("writing");
    let cache = dir.join("cache");
    let compile = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        cmd.env("SCIVOLO_CACHE", &cache).arg("--cp").arg(&jar).arg("-d").arg(&out).arg(&source);
        let compiled = cmd.output().expect("running scivolo-jvm");
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    };
    let entries = || -> Vec<PathBuf> {
        let listed = std::fs::read_dir(cache.join("tasty-nir")).map(|d| d.flatten().map(|e| e.path()));
        listed.map(|d| d.filter(|p| p.join(lower::CACHE_SOURCE).exists()).collect()).unwrap_or_default()
    };
    let marker =
        |entry: &Path| std::fs::metadata(entry.join("macrolib/Macros.lowered")).and_then(|m| m.modified());

    compile();
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "FromTasty"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "6\n");
    let first = entries();
    assert_eq!(first.len(), 1, "{first:?}");
    let lowered = marker(&first[0]).expect("a lowered TASTy file");

    compile();
    assert_eq!((entries(), marker(&first[0]).ok()), (first.clone(), Some(lowered)));

    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(&jar).and_then(|f| f.set_modified(later)).expect("touching");
    compile();
    assert_eq!(entries().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_macro_call_runs_from_the_tasty_of_a_class_directory() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tmp/jvm-test/from-tasty-dir").join(std::process::id().to_string());
    let (classes, source, out) = (dir.join("classes"), dir.join("FromDir.scala"), dir.join("out"));
    let jar = std::fs::File::open(root().join("tests/macros/lib/macros-jvm.jar")).expect("the jar");
    zip::ZipArchive::new(jar).and_then(|mut z| z.extract(&classes)).expect("extracting the jar");
    let code = "object FromDir:\n  def main(args: Array[String]) = println(macrolib.Macros.twice(3))\n";
    std::fs::write(&source, code).expect("writing");
    let cache = dir.join("cache");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cmd.env("SCIVOLO_CACHE", &cache).arg("--cp").arg(&classes).arg("-d").arg(&out).arg(&source);
    let compiled = cmd.output().expect("running scivolo-jvm");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), classes.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "FromDir"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "6\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Compiles `code` as tmp/jvm-test/from-tasty-33/`name`.scala with only the macro library built
/// by Scala 3.3.3 (`tests/macros/lib/Legacy33.scala`) on the classpath, in a cache of its own.
fn compile_over_legacy(name: &str, code: &str) -> (PathBuf, PathBuf, Output) {
    let dir = root().join("tmp/jvm-test/from-tasty-33").join(format!("{name}-{}", std::process::id()));
    let (source, out) = (dir.join(format!("{name}.scala")), dir.join("out"));
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test/from-tasty-33");
    std::fs::write(&source, code).expect("writing");
    let jar = root().join("tests/macros/lib/legacy33.jar");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cmd.env("SCIVOLO_CACHE", dir.join("cache")).arg("--cp").arg(&jar).arg("-d").arg(&out).arg(&source);
    (dir, out, cmd.output().expect("running scivolo-jvm"))
}

#[test]
fn macros_built_by_scala_3_3_run_from_tasty() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "case class P(a: Int, b: String)\n\
                case class Q(n: Int)\n\
                object Q:\n  given Conversion[Q, Q] = q => q\n\
                object Legacy33:\n  def main(args: Array[String]): Unit =\n\
                \x20   println(legacy.Legacy.kind[List[Int]])\n\
                \x20   println(legacy.Legacy.kind[String])\n\
                \x20   println(legacy.Legacy.fields[P])\n\
                \x20   println(legacy.Legacy.members[P])\n\
                \x20   println(legacy.Legacy.converted[Q])\n\
                \x20   println(legacy.Legacy.preferred[String])\n\
                \x20   println(legacy.Legacy.escaping[String])\n";
    let (dir, out, compiled) = compile_over_legacy("Legacy33", code);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (jar, library) =
        (root().join("tests/macros/lib/legacy33.jar"), root().join("ref/libs/scala-library-3.9.0.jar"));
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Legacy33"]).output();
    let expected = "list of scala.Int\nother java.lang.String\n2\nP P 1\nto Q\n\
                    scala.collection.immutable.List[scala.Predef.String]\n\
                    0:scala.Predef.String,1:scala.Int\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_macro_implementation_read_from_tasty_is_refused_by_name() {
    let refused = |name: &str, call: &str, message: &str| {
        let code = format!(
            "object {name}:\n  def main(args: Array[String]): Unit = println(legacy.Legacy.{call})\n"
        );
        let (dir, _, compiled) = compile_over_legacy(name, &code);
        assert!(!compiled.status.success());
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(stderr.contains(message), "{stderr}");
        let _ = std::fs::remove_dir_all(&dir);
    };
    let file = "a macro implementation read from TASTy: reading TASTy does not support type tree of \
                another kind read from TASTy (legacy.Refused)";
    refused("RefusedFile", "refusedFile", file);
    let caught = "a macro implementation the VM cannot run: type tree of another kind read from TASTy \
                  (legacy.Unread$.size)";
    refused("CaughtStub", "caught", caught);
}

#[test]
fn a_refused_macro_expansion_names_its_reason_in_the_file_it_refuses() {
    let code = "object InFile:\n  def main(args: Array[String]): Unit = println(legacy.Legacy.refusedFile)\n";
    let (dir, _, _) = compile_over_legacy("InFile", code);
    let other = dir.join("Other.scala");
    std::fs::write(&other, "object Other:\n  val x = 1\n").expect("writing");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cmd.env("SCIVOLO_CACHE", dir.join("cache")).arg("--cp").arg(root().join("tests/macros/lib/legacy33.jar"));
    cmd.arg("-d").arg(dir.join("out")).arg(dir.join("InFile.scala")).arg(&other);
    let compiled = cmd.output().expect("running scivolo-jvm");

    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!compiled.status.success());
    let reason = "InFile.scala: the typer does not support a macro implementation read from TASTy";
    assert!(stderr.contains(reason), "{stderr}");
}

/// Compiles `code` as tmp/jvm-test/`name`.scala and expects a refusal containing `message`.
fn refuses(name: &str, code: &str, message: &str) {
    let source = root().join(format!("tmp/jvm-test/{name}.scala"));
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    std::fs::write(&source, code).expect("writing");
    let (_, compiled) = compile(name, &source);
    assert!(!compiled.status.success());
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(stderr.contains(message), "{stderr}");
}

#[test]
fn a_jdk_method_s_signature_erases_a_type_parameter_to_its_bound() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let source = root().join("tmp/jvm-test/boundsig.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "object Boundsig { def d = classOf[String].getAnnotation(classOf[Deprecated]) }";
    std::fs::write(&source, code).expect("writing");
    let (out, compiled) = compile("boundsig", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let tasty = std::fs::read(out.join("Boundsig.tasty")).expect("Boundsig.tasty");
    assert!(tasty.windows(b"Annotation".len()).any(|w| w == b"Annotation"), "a signature of `Annotation`");
}

#[test]
fn a_definition_the_tasty_pickler_lacks_is_refused() {
    let code = "class tag extends scala.annotation.StaticAnnotation\n\
                trait B { def f: Int @tag = 1; def g: Int @tag = 2; def h(b: Boolean) = if b then f else g }";
    refuses("refusedtasty", code, "an annotated type of several annotation trees");
    let code = "import scala.annotation.unchecked.uncheckedVariance as uV\n\
                class C[+A](val m: Map[A @uV, A @uV])";
    refuses("refusedaccessor", code, "an annotated type of several annotation trees");
    let code = "class ann(x: String) extends scala.annotation.StaticAnnotation\n\
                class Box[A](val v: (A, Int @ann(\"a\")))\n\
                object M { def b: Box[Int @ann(\"b\")] = ???; val r = b.v }";
    refuses("refusedtraced", code, "traced to one of several annotation trees with arguments");
}

/// Writes `files`, each a name and its code, into tmp/jvm-test/`name`.
fn written(name: &str, files: &[(&str, &str)]) -> Vec<PathBuf> {
    let dir = root().join("tmp/jvm-test").join(name);
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test");
    let write = |&(file, code): &(&str, &str)| {
        let path = dir.join(file);
        std::fs::write(&path, code).expect("writing");
        path
    };
    files.iter().map(write).collect()
}

#[test]
fn an_annotated_type_other_files_give_too_pickles_as_alone() {
    let sources = written(
        "annotatedunit",
        &[
            (
                "a.scala",
                "class tag extends scala.annotation.StaticAnnotation\ntrait A { def f: Int @tag = 1; def h = f }\n",
            ),
            ("b.scala", "trait B { def g: Int @tag = 2 }\n"),
        ],
    );
    let (unit, compiled) = compile_all("annotatedunit-unit", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (alone, compiled) = compile("annotatedunit-alone", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for name in ["A.tasty", "A.class", "tag.tasty"] {
        let bytes = |out: &Path| std::fs::read(out.join(name)).expect("an output file");
        assert!(bytes(&unit) == bytes(&alone), "{name} differs");
    }
}

#[test]
fn an_annotated_type_inferred_from_another_file_with_its_own_tree_is_refused() {
    let sources = written(
        "annotatedfrom",
        &[
            (
                "a.scala",
                "class tag(n: Int) extends scala.annotation.StaticAnnotation\nobject A { def x: Int @tag(1) = 1 }\n",
            ),
            ("b.scala", "object B { def y: Int @tag(2) = 2; def f = A.x }\n"),
        ],
    );
    let (_, compiled) = compile_all("annotatedfrom-out", &sources);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(stderr.contains("b.scala: ") && stderr.contains("several annotation trees"), "{stderr}");
}

#[test]
fn a_use_of_a_well_known_class_the_unit_removes_is_refused() {
    let code = "package scala { object Unit }\npackage p { class U { def t = () } }\n";
    refuses("unitremoved", code, "a reference to a library symbol a definition of the unit replaces");
}

#[test]
fn a_definition_of_scala_unit_is_the_well_known_unit() {
    let source = root().join("tmp/jvm-test/unitdefined.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "package scala { final abstract class Unit private extends AnyVal }\n\
                package p { class U { def t = summon[scala.reflect.ClassTag[Unit]] } }\n";
    std::fs::write(&source, code).expect("writing");
    let (out, compiled) = compile("unitdefined", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let u = std::fs::read(out.join("p/U.class")).expect("p/U.class");
    assert!(u.windows(12).any(|w| w == b"UnitManifest"), "ClassTag.Unit not referred to");
}

#[test]
fn any_val_of_a_unit_of_several_files_is_the_well_known_any_val() {
    let any_val = "package scala\nimport scala.language.`2.13`\n\
                   transparent abstract class AnyVal extends Any, Matchable {\n\
                   def getClass(): Class[? <: AnyVal] = null.asInstanceOf[Class[? <: AnyVal]]\n}\n";
    let value = "final class V(private val n: Int) extends AnyVal { def twice: Int = n * 2 }\n";
    let sources = written("anyvalunit", &[("AnyVal.scala", any_val), ("v.scala", value)]);
    let out = root().join("tmp/jvm-test/anyvalunit-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part()
        .args(["--leave-out-refused", "-d"])
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-jvm");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!stderr.contains("AnyVal.scala: ") && !stderr.contains("v.scala: "), "{stderr}");
    let companion = std::fs::read(out.join("V$.class")).expect("V$.class");
    assert!(companion.windows(15).any(|w| w == b"twice$extension"), "{stderr}");
}

#[test]
fn a_tuple_class_of_the_unit_extends_its_generic_tuple() {
    let tuple2 = "package scala\nimport scala.language.`2.13`\n\
                  final case class Tuple2[+T1, +T2](_1: T1, _2: T2) extends Product2[T1, T2]\n";
    let user =
        "object Use { def t: Tuple = Tuple2(1, \"a\"); def p: Int *: String *: EmptyTuple = (1, \"a\") }\n";
    let main = "object Main {\n\
                \x20 def main(args: Array[String]): Unit = {\n\
                \x20   val tup2: Tuple = 1 *: 2 *: Tuple()\n\
                \x20   tup2 match\n\
                \x20     case Tuple() => println(\"empty\")\n\
                \x20     case (1, 2) => println(\"pair\")\n\
                \x20   val any: Any = (3, 4)\n\
                \x20   println(any.isInstanceOf[NonEmptyTuple])\n\
                \x20   any match\n\
                \x20     case h *: t => println(s\"cons $h $t\")\n\
                \x20     case _ => println(\"other\")\n\
                \x20 }\n\
                }\n";
    let sources =
        written("tupleunit", &[("Tuple2.scala", tuple2), ("use.scala", user), ("main.scala", main)]);
    let unit = root().join("tmp/jvm-test/tupleunit-out");
    let _ = std::fs::remove_dir_all(&unit);
    let run = scalalib_part().arg("-d").arg(&unit).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let (alone, compiled) = compile("tupleunit-alone", &sources[1]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for name in ["Use.class", "Use$.class", "Use.tasty"] {
        let bytes = |out: &Path| std::fs::read(out.join(name)).expect("a class file");
        assert!(bytes(&unit) == bytes(&alone), "{name} differs");
    }
    let class = std::fs::read(unit.join("scala/Tuple2.class")).expect("Tuple2.class");
    let has = |s: &str| class.windows(s.len()).any(|w| w == s.as_bytes());
    assert!(!has("$times$colon") && has("productIterator"), "Tuple2.class extends *: or lacks forwarders");
    if Command::new("java").arg("-version").output().is_err() {
        return;
    }
    let classpath =
        format!("{}:{}", root().join("ref/libs/scala-library-3.9.0.jar").display(), unit.display());
    let run = Command::new("java")
        .args(["-Xverify:all", "-cp", &classpath, "Main"])
        .output()
        .expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "pair\ntrue\ncons 3 (4)\n");
}

#[test]
fn var_handles_of_mixed_in_lazy_values_come_first() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "trait T { lazy val t: String = \"t\" }\n\
                class Lz extends T { lazy val a: String = \"a\"; lazy val b: String = \"b\" }\n";
    let sources = written("lazyhandles-src", &[("lz.scala", code)]);
    let (out, compiled) = compile("lazyhandles", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Lz.class")).expect("Lz.class");
    let at = |n: &str| class.windows(n.len()).position(|w| w == n.as_bytes()).expect(n);
    assert!(at("t$lzy1$lzyHandle") < at("b$lzy1$lzyHandle"));
    assert!(at("b$lzy1$lzyHandle") < at("a$lzy1$lzyHandle"));
}

#[test]
fn lazy_values_initialize_through_var_handles_on_the_jvm() {
    runs_on_the_jvm("lazyhandles", "Lazyhandles");
}

/// A class with lazy values and a `given` alias.
const LAZY_CLASS: &str = "class NoJdk { lazy val a: String = \"a\"; given Int = 1 }\n";

/// Runs scivolo-jvm on `source` into tmp/jvm-test/`name` with `JAVA_HOME` set to `java_home`, no
/// `java` on the `PATH`.
fn compile_with_java_home(name: &str, source: &Path, java_home: Option<&Path>) -> (PathBuf, Output) {
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.env_remove("JAVA_HOME").env("PATH", "");
    if let Some(home) = java_home {
        command.env("JAVA_HOME", home);
    }
    (out.clone(), command.arg("-d").arg(&out).arg(source).output().expect("running scivolo-jvm"))
}

/// Class file bytes of `name` with `methods`, each its flags, name and descriptor.
fn class_bytes(name: &str, methods: &[(u16, &str, &str)]) -> Vec<u8> {
    let mut class = classfile::ClassFile::new(classfile::ACC_PUBLIC, name, "java/lang/Object", &[]);
    class.inner_classes(&[classfile::InnerClass {
        inner: "java/lang/invoke/MethodHandles$Lookup".into(),
        outer: Some("java/lang/invoke/MethodHandles".into()),
        name: Some("Lookup".into()),
        flags: classfile::ACC_PUBLIC | classfile::ACC_STATIC | classfile::ACC_FINAL,
    }]);
    for &(access, method, descriptor) in methods {
        class.method(access | classfile::ACC_ABSTRACT, method, descriptor, None);
    }
    class.bytes(&mut |_, _| None).expect("a class file")
}

/// Creates tmp/jvm-test/`name`, a JDK whose `lib/ct.sym` holds `classes`, names and class files.
fn jdk_of(name: &str, classes: &[(&str, Vec<u8>)]) -> PathBuf {
    let home = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("bin")).expect("bin");
    std::fs::create_dir_all(home.join("lib")).expect("lib");
    std::fs::write(home.join("bin/java"), "").expect("bin/java");
    let entry = |(class, bytes): &(&str, Vec<u8>)| (format!("H/java.base/{class}.sig"), bytes.clone());
    let entries: Vec<(String, Vec<u8>)> = classes.iter().map(entry).collect();
    let files: Vec<(String, &[u8])> = entries.iter().map(|(n, b)| (n.clone(), &b[..])).collect();
    jvmgen::jar::write(&home.join("lib/ct.sym"), &files, None).expect("ct.sym");
    home
}

#[test]
fn lazy_values_compile_the_same_without_a_readable_jdk() {
    let sources = written("nojdk-src", &[("nojdk.scala", LAZY_CLASS)]);
    let (without, compiled) = compile_with_java_home("nojdk", &sources[0], None);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not compared");
        return;
    }
    let (with, compiled) = compile("withjdk", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = |dir: &Path| std::fs::read(dir.join("NoJdk.class")).expect("NoJdk.class");
    assert!(class(&without) == class(&with));
}

#[test]
fn a_lazy_value_on_a_jdk_without_var_handle_is_refused() {
    let object = class_bytes("java/lang/Object", &[]);
    let home = jdk_of("jdk8", &[("java/lang/Object", object)]);
    let sources = written("oldjdk-src", &[("nojdk.scala", LAZY_CLASS)]);
    let (out, compiled) = compile_with_java_home("oldjdk", &sources[0], Some(&home));
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success(), "{stderr}");
    assert!(stderr.contains("lazy values on a JDK without VarHandle"), "{stderr}");
    assert!(!out.join("NoJdk.class").exists());
}

#[test]
fn a_lazy_value_on_a_jdk_without_polymorphic_compare_and_set_is_refused() {
    use classfile::{ACC_PUBLIC, ACC_STATIC};
    let classes = [
        (
            "java/lang/invoke/MethodHandles",
            class_bytes(
                "java/lang/invoke/MethodHandles",
                &[(ACC_PUBLIC | ACC_STATIC, "lookup", "()Ljava/lang/invoke/MethodHandles$Lookup;")],
            ),
        ),
        (
            "java/lang/invoke/MethodHandles$Lookup",
            class_bytes(
                "java/lang/invoke/MethodHandles$Lookup",
                &[(
                    ACC_PUBLIC,
                    "findVarHandle",
                    "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/invoke/VarHandle;",
                )],
            ),
        ),
        (
            "java/lang/invoke/VarHandle",
            class_bytes(
                "java/lang/invoke/VarHandle",
                &[(ACC_PUBLIC, "compareAndSet", "([Ljava/lang/Object;)Z")],
            ),
        ),
    ];
    let home = jdk_of("jdk-plain-cas", &classes);
    let sources = written("plaincas-src", &[("nojdk.scala", LAZY_CLASS)]);
    let (out, compiled) = compile_with_java_home("plaincas", &sources[0], Some(&home));
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success(), "{stderr}");
    assert!(stderr.contains("compareAndSet is not signature polymorphic"), "{stderr}");
    assert!(!out.join("NoJdk.class").exists());
}

#[test]
fn a_pattern_of_a_generic_java_class_its_scrutinee_conforms_to_tests_null() {
    let java = "package jn;\nabstract class MainN<K, V> {}\n";
    let scala = "package jn\nclass Use[K, V] { def h(p: MainN[K, V]): Int = p match { case vn: MainN[?, ?] => 2 } }\n";
    let sources = written("javapattern-src", &[("MainN.java", java), ("Use.scala", scala)]);
    let (out, compiled) = compile_all("javapattern", &sources);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let javac = Command::new("javac").arg("--version").output().is_ok();
    assert!(compiled.status.success() || !javac && stderr.contains("javac"), "{stderr}");
    let class = std::fs::read(out.join("jn/Use.class")).expect("jn/Use.class");
    let null_test = [0x2b, 0x4d, 0x2c, 0xc6];
    assert!(class.windows(4).any(|w| w == null_test), "no `ifnull` on the scrutinee");
}

#[test]
fn the_enclosing_method_descriptor_adds_no_inner_class() {
    let code = "class Enc {\n  def sp: java.util.Map.Entry[String, String] =\n    \
                new java.util.AbstractMap.SimpleEntry[String, String](\"a\", \"b\") {}\n}\n";
    let sources = written("enclosingmethod-src", &[("enc.scala", code)]);
    let (out, compiled) = compile("enclosingmethod", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Enc$$anon$1.class")).expect("Enc$$anon$1.class");
    let entry = [&[1, 0, 19][..], b"java/util/Map$Entry"].concat();
    assert!(!class.windows(entry.len()).any(|w| w == entry), "an InnerClasses entry of Map$Entry");
}

#[test]
fn the_library_sees_the_jdk_17_api() {
    let code = "package p\nabstract class E extends java.util.concurrent.Executor\n\
                trait T extends java.util.concurrent.ExecutorService\n\
                abstract class A extends E with T\n";
    let sources = written("jdk17view", &[("a.scala", code)]);
    let out = root().join("tmp/jvm-test/jdk17view-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part().arg("-d").arg(&out).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("p/A.class")).expect("p/A.class");
    assert!(!class.windows(5).any(|w| w == b"close"), "a forwarder to JDK 19's ExecutorService.close");
}

/// Runs scivolo-jvm `--scalalib` on `files` (name, code) as the whole library into
/// tmp/jvm-test/`name`-out, with no library jar to be found (ADR 0146).
fn library_alone(name: &str, files: &[(&str, &str)]) -> (PathBuf, Output) {
    let sources = written(name, files);
    let mut command = only_with(name, &[]);
    command.arg("--scalalib");
    compile_against(&format!("{name}-out"), &sources, command)
}

#[test]
fn the_library_is_typed_from_its_sources_alone() {
    let any_val = "package scala\ntransparent abstract class AnyVal extends Any, Matchable\n";
    let unit = "package scala\nfinal abstract class Unit private extends AnyVal\n";
    let boolean = "package scala\nfinal abstract class Boolean private extends AnyVal { def &&(x: Boolean): Boolean }\n";
    let runtime = "package scala.runtime\nclass ModuleSerializationProxy(c: Class[?])\n";
    let predef = "package scala\nobject Predef { def identity[A](x: A): A = x }\n";
    let user = "package p\nclass C { def u: Unit = (); def s: String = identity(\"s\") }\n";
    let files = [
        ("AnyVal.scala", any_val),
        ("Unit.scala", unit),
        ("Boolean.scala", boolean),
        ("Proxy.scala", runtime),
        ("Predef.scala", predef),
        ("c.scala", user),
    ];
    let (out, run) = library_alone("libalone", &files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("p/C.class")).expect("p/C.class");
    assert!(class.windows(13).any(|w| w == b"scala/Predef$"), "identity is Predef's");
}

#[test]
fn a_library_without_predef_is_refused() {
    let unit = "package scala\nfinal abstract class Unit private extends AnyVal\n";
    let any_val = "package scala\ntransparent abstract class AnyVal extends Any, Matchable\n";
    let (_, run) = library_alone("libnopredef", &[("Unit.scala", unit), ("AnyVal.scala", any_val)]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("scala.Predef missing from the library"), "{stderr}");
}

#[test]
fn a_library_whose_predef_is_refused_names_it() {
    let unit = "package scala\nfinal abstract class Unit private extends AnyVal\n";
    let any_val = "package scala\ntransparent abstract class AnyVal extends Any, Matchable\n";
    let predef = "package scala\nimport scala.language.`2.13`\nobject Predef\n";
    let files = [("Unit.scala", unit), ("AnyVal.scala", any_val), ("Predef.scala", predef)];
    let (_, run) = library_alone("librefusedpredef", &files);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("scala.Predef missing from the library, after refusing"), "{stderr}");
    assert!(stderr.contains("Predef.scala: "), "{stderr}");
}

#[test]
fn a_tuple_class_with_a_class_parent_is_refused() {
    let code = "package scala\nimport scala.language.`2.13`\nabstract class Base\n\
                final case class Tuple2[+T1, +T2](_1: T1, _2: T2) extends Base with Product2[T1, T2]\n";
    refuses("tupleclassparent", code, "a tuple class with a class parent");
}

#[test]
fn an_alias_of_the_unit_a_library_class_refers_to_is_completed() {
    let package = "package object scala { type Iterator[+A] = scala.collection.Iterator[A] }\n";
    let user = "package scala.collection\nobject Use { def s(it: Iterator[Int]) = \
                new convert.impl.IntIteratorStepper(it) }\n";
    let sources = written("aliasunit", &[("use.scala", user), ("package.scala", package)]);
    let out = root().join("tmp/jvm-test/aliasunit-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part().arg("-d").arg(&out).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// `scala.collection.+:.unapply`'s parameter `C & SeqOps[A, CC, C]` erases as dotty's does.
#[test]
fn a_type_parameter_in_a_scala2_intersection_erases_to_its_bound() {
    let code = "package scala.collection\nimport scala.language.`2.13`\n\
                object Dom { def one[A, C <: SeqOps[A, Seq, C]](t: C & SeqOps[A, Seq, C]): Int = 3 }\n";
    let sources = written("scala2dominator", &[("dom.scala", code)]);
    let out = root().join("tmp/jvm-test/scala2dominator-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part().arg("-d").arg(&out).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("scala/collection/Dom$.class")).expect("Dom$.class");
    let descriptor = b"(Lscala/collection/SeqOps;)I";
    assert!(class.windows(descriptor.len()).any(|w| w == descriptor), "one erases to (SeqOps)Int");
}

/// Scala 2 erasure of `Tab & C` with `C <: Ta & Tb`: `C` is one part, a class of its own, so the
/// descriptor takes `C`'s erasure `Ta`; the `LocalVariableTable` erases `C` as an abstract type,
/// which `Tab` shadows, as dotty's do.
#[test]
fn an_intersection_bound_in_a_scala2_intersection_stays_one_part() {
    let code = "package scala.collection\nimport scala.language.`2.13`\n\
                trait Ta\ntrait Tb\ntrait Tab extends Ta with Tb\n\
                object Dom { def two[C <: Ta & Tb](x: Tab & C): Int = 1 }\n";
    let sources = written("scala2andbound", &[("dom.scala", code)]);
    let out = root().join("tmp/jvm-test/scala2andbound-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .arg("-d")
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("scala/collection/Dom$.class")).expect("Dom$.class");
    let has = |s: &[u8]| class.windows(s.len()).any(|w| w == s);
    assert!(has(b"(Lscala/collection/Ta;)I"), "two erases to (Ta)Int");
    let tab = b"Lscala/collection/Tab;";
    let utf8 = [&[1, 0, tab.len() as u8][..], tab].concat();
    assert!(has(&utf8), "the LocalVariableTable types x as Tab");
}

#[test]
fn a_class_extending_a_namesake_with_statements_of_another_file_compiles() {
    let sources = written(
        "localdummyunit",
        &[
            ("a.scala", "package p\ntrait M { println(1) }\n"),
            ("b.scala", "package q\ntrait M extends p.M { println(2) }\n"),
        ],
    );
    let (_, compiled) = compile_all("localdummyunit-out", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

#[test]
fn a_javalib_member_the_jdk_lacks_is_not_found() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object R { def f = java.lang.ProcessBuilder.nullFile }";
    refuses("refusedjdk", code, "value nullFile is not a member of object ProcessBuilder");
    let code = "object R { def f(m: java.util.HashMap[String, String]) = m.usingEntry }";
    refuses("refusedjdkhelper", code, "member not found");
}

#[test]
fn a_java_annotation_with_an_argument_that_is_no_constant_is_refused() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "class R { @java.beans.Transient(sys.props.isEmpty) def f = 1 }";
    refuses("refusedannotation", code, "Java annotation arguments other than constants");
}

#[test]
fn a_refused_file_refuses_the_unit() {
    let dir = root().join("tmp/jvm-test/refusedunit");
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test");
    let files = [
        (
            "a.scala",
            "trait Show { def text: String }\nobject Show { given Show with { def text = \"default\" } }\ndef show(using s: Show): String = s.text\n",
        ),
        (
            "b.scala",
            "import scala.language.`3.0-migration`\ngiven Show = new Show { def text = \"custom\" }\n",
        ),
        ("c.scala", "@main def run(): Unit = println(show)\n"),
    ];
    let sources: Vec<PathBuf> = files
        .iter()
        .map(|(name, code)| {
            let path = dir.join(name);
            std::fs::write(&path, code).expect("writing");
            path
        })
        .collect();
    let (out, compiled) = compile_all("refusedunit-out", &sources);
    assert!(!compiled.status.success());
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(stderr.contains("b.scala: "), "{stderr}");
    assert!(!out.exists(), "{out:?} written");

    let _ = std::fs::remove_dir_all(&out);
    let left_out = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .args(["--leave-out-refused", "-d"])
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-jvm");
    assert!(!left_out.status.success());
    assert!(out.join("run.class").exists(), "{}", String::from_utf8_lossy(&left_out.stderr));
}

#[test]
fn null_comparisons_of_annotated_type_parameters_run_on_the_jvm() {
    runs_on_the_jvm("annotatedequality", "annotatedequality");
}

#[test]
fn assignments_to_getters_with_using_clauses_call_their_setters() {
    runs_on_the_jvm("usingsetters", "usingsetters");
}

#[test]
fn inline_values_folding_final_values_of_objects_run_on_the_jvm() {
    runs_on_the_jvm("foldedinlinevals", "foldedinlinevals");
}

#[test]
fn self_types_aliased_after_the_inheriting_class_conform() {
    runs_on_the_jvm("laterselfaliases", "laterselfaliases");
}

#[test]
fn members_of_a_self_typed_class_leave_selections_to_conversions() {
    runs_on_the_jvm("selftypeviews", "selftypeviews");
}

#[test]
fn members_both_sides_of_a_self_type_share_need_no_joint_member() {
    runs_on_the_jvm("selftypeproxies", "selftypeproxies");
}

#[test]
fn java_fields_assigned_in_traits_extending_their_class_cast_this() {
    runs_on_the_jvm("traitjavafields", "traitjavafields");
}

#[test]
fn value_classes_over_value_classes_unbox_their_values() {
    runs_on_the_jvm("nestedvalueclasses", "Nestedvalueclasses");
}

#[test]
fn ambiguous_imported_extensions_fall_back_to_the_receivers_implicit_scope() {
    runs_on_the_jvm("ambiguousextensions", "ambiguousextensions");
}

#[test]
fn extensions_in_scope_without_their_using_arguments_fall_back_to_the_implicit_scope() {
    runs_on_the_jvm("extensionusingfallback", "extensionusingfallback");
}

#[test]
fn members_of_implicit_class_companions_are_chosen_by_their_arguments() {
    runs_on_the_jvm("implicitclassapply", "implicitclassapply");
}

#[test]
fn protected_fields_of_jdk_classes_are_read_and_assigned_as_fields() {
    runs_on_the_jvm("javaparamfields", "javaparamfields");
}

#[test]
fn imported_extension_alternatives_precede_the_receivers_implicit_scope() {
    runs_on_the_jvm("extensionalternatives", "extensionalternatives");
}

#[test]
fn lambdas_against_generic_java_sams_infer_their_results() {
    runs_on_the_jvm("javagenericsams", "javagenericsams");
}

#[test]
fn singleton_types_of_transparent_inline_calls_run_on_the_jvm() {
    runs_on_the_jvm("inlinedsingletons", "inlinedsingletons");
}

#[test]
fn top_level_private_opaque_types_run_on_the_jvm() {
    runs_on_the_jvm("privateopaques", "privateopaques");
}

#[test]
fn enum_cases_precede_proxies_of_classes_other_files_add_to_the_package() {
    runs_on_the_jvm("enumcaseproxies", "p.enumcaseproxies");
}

#[test]
fn conversions_for_applied_members_keep_the_constraint_of_the_arguments() {
    runs_on_the_jvm("viewargconstraints", "Test");
}

#[test]
fn conversions_for_auto_tupled_arguments_keep_no_constraint_of_the_tuple() {
    runs_on_the_jvm("viewtupledargs", "Test");
}

#[test]
fn a_conversion_whose_members_both_apply_is_refused() {
    let code = "import scala.language.implicitConversions\n\
                trait Name[A]:\n  def name: String\n\
                given [X]: Name[X] with\n  def name = \"generic\"\n\
                class Box:\n  def get(s: String): String = s\n\
                class Ops[A](b: Box):\n\
                \x20 def get(x: List[A])(using n: Name[A]): String = n.name\n\
                \x20 def get(x: A)(using n: Name[A]): String = n.name\n\
                given [A]: Conversion[Box, Ops[A]] = Ops(_)\n\
                object Viewambiguous:\n  def run = Box().get(List(1))\n";
    refuses("viewambiguous", code, "ambiguous overload");
}

#[test]
fn private_static_members_are_named_by_their_object() {
    let source = root().join("tests/jvm/privatestatics/privatestatics.scala");
    let (out, compiled) = compile("privatestatics-names", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Base.class")).expect("Base.class");
    assert!(
        class.windows(b"Base$$$hidden".len()).any(|w| w == b"Base$$$hidden"),
        "dotty's name Base$$$hidden"
    );
    runs_on_the_jvm("privatestatics", "Privatestatics");
}

#[test]
fn using_defaults_of_open_and_nullable_types_run_on_the_jvm() {
    runs_on_the_jvm("showingdefaults", "showingdefaults");
}

#[test]
fn extractors_beside_a_method_of_their_name_take_the_alias_companion() {
    runs_on_the_jvm("aliasextractors", "aliasextractors");
}

#[test]
fn curried_calls_of_lifted_arguments_eta_expand_against_a_function_type() {
    runs_on_the_jvm("liftedeta", "liftedeta");
}

#[test]
fn extensions_in_scope_take_receivers_of_wildcard_types() {
    runs_on_the_jvm("wildcardextensions", "wildcardextensions");
}

#[test]
fn implicit_values_fit_their_singleton_types() {
    runs_on_the_jvm("singletongivens", "singletongivens");
}

#[test]
fn value_classes_over_primitive_bounded_parameters_box_in_signatures() {
    runs_on_the_jvm("boundvalueclasses", "Boundvalueclasses");
}

#[test]
fn parameters_bounded_by_singleton_types_erase_to_their_widened_bounds() {
    runs_on_the_jvm("singletonbounds", "Singletonbounds");
}

#[test]
fn match_types_over_method_type_parameters_reduce_before_their_bounds_replace_them() {
    runs_on_the_jvm("matchresults", "Matchresults");
}

#[test]
fn signatures_of_results_of_erased_context_functions_take_their_parameters() {
    runs_on_the_jvm("erasedcontexts", "Erasedcontexts");
}

#[test]
fn objects_extending_jdk_classes_get_no_forwarders_to_their_fields() {
    runs_on_the_jvm("javafieldforwarders", "Javafieldforwarders");
}

#[test]
fn members_of_flexible_abstract_types_are_found() {
    runs_on_the_jvm("flexiblemembers", "flexiblemembers");
}

#[test]
fn java_classes_qualify_callees_of_placeholder_functions() {
    runs_on_the_jvm("javastaticplaceholders", "javastaticplaceholders");
}

#[test]
fn case_class_companions_type_placeholder_functions() {
    runs_on_the_jvm("caseclassplaceholders", "caseclassplaceholders");
}

#[test]
fn class_tags_of_context_function_types_name_their_function_class() {
    runs_on_the_jvm("contextfunctiontags", "contextfunctiontags");
}

#[test]
fn pattern_alternatives_of_which_one_narrows_keep_the_bounds_before() {
    runs_on_the_jvm("gadtalternatives", "gadtalternatives");
}

#[test]
fn extractors_named_by_aliases_without_a_term_use_the_class_companion() {
    runs_on_the_jvm("aliasextractorobjects", "aliasextractorobjects");
}

#[test]
fn universal_traits_completed_in_a_parent_cycle_keep_their_any_parent() {
    runs_on_the_jvm("universalcycleparents", "universalcycleparents");
}

#[test]
fn imported_terms_beat_constructor_proxies_of_the_package() {
    runs_on_the_jvm("importedproxyterms", "importedproxyterms.Test");
}

#[test]
fn methods_applicable_alone_beat_inapplicable_result_applies() {
    runs_on_the_jvm("overloadvalueapplies", "overloadvalueapplies");
}

#[test]
fn imported_aliases_of_one_type_are_the_same_reference_before_completion() {
    runs_on_the_jvm("importedaliases", "importedaliases.importedaliases");
}

#[test]
fn inline_accessors_pass_repeated_parameters_on() {
    runs_on_the_jvm("inlinevarargaccessors", "inlinevarargaccessors");
}

#[test]
fn hard_unions_compared_part_by_part_keep_their_variables_hard() {
    runs_on_the_jvm("hardunionvars", "hardunionvars");
}

#[test]
fn flexible_results_of_wildcard_receivers_avoid_the_closure_parameter() {
    runs_on_the_jvm("flexibleescapes", "flexibleescapes");
}

#[test]
fn unions_with_boxed_unit_erase_to_object() {
    runs_on_the_jvm("boxedunitlubs", "boxedunitlubs");
}

#[test]
fn extension_calls_of_the_implicit_scope_ignore_the_expected_type_until_adapted() {
    runs_on_the_jvm("shownsettings", "shownsettings");
}

#[test]
fn in_scope_extensions_the_expected_type_rejects_fall_back_to_the_implicit_scope() {
    runs_on_the_jvm("inscopeextensionfallback", "inscopeextensionfallback");
}

#[test]
fn method_values_whose_member_does_not_take_the_parameters_convert_the_qualifier() {
    runs_on_the_jvm("etaqualifiers", "etaqualifiers");
}

#[test]
fn branches_of_this_and_a_value_class_value_stay_unboxed() {
    runs_on_the_jvm("valueclassbranches", "Test");
}

#[test]
fn static_fields_of_local_value_qualifiers_elide_their_load() {
    runs_on_the_jvm("staticqualifiers", "Test");
}

#[test]
fn partial_functions_in_partial_functions_expand_innermost_first() {
    runs_on_the_jvm("nestedpartialfunctions", "Test");
}

#[test]
fn local_methods_lifted_into_their_local_object_are_called_on_this() {
    runs_on_the_jvm("localobjectmethods", "Test");
}

#[test]
fn trys_of_this_and_a_value_class_value_stay_unboxed() {
    runs_on_the_jvm("valueclasstry", "Test");
}

#[test]
fn inline_call_prefixes_through_an_inline_call_bind_their_value() {
    runs_on_the_jvm("unstableinlineprefix", "Test");
}

#[test]
fn lambdas_of_local_objects_calling_capturing_local_methods_take_this() {
    runs_on_the_jvm("localobjectlambdas", "Test");
}

#[test]
fn enum_cases_with_an_explicit_companion_number_their_classes_before_the_shared_one() {
    runs_on_the_jvm("enumcompanionanon", "Test");
}

#[test]
fn private_constructors_of_value_classes_are_public() {
    runs_on_the_jvm("valueclassctors", "Test");
}

#[test]
fn java_results_under_explicit_nulls_keep_their_generic_signatures() {
    runs_on_the_jvm("flexiblesignatures", "Test");
}

#[test]
fn class_parameters_only_javalib_declares_are_not_members_of_jdk_classes() {
    runs_on_the_jvm("jdkonlymembers", "jdkonlymembers");
}
