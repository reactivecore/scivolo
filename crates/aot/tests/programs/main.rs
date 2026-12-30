mod exported;
mod linked;
mod multithreading;
mod optional;
mod together;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// How long every compile and run may take: 20 s, 120 s in CI.
fn timeout() -> Duration {
    Duration::from_secs(if std::env::var_os("CI").is_some() { 120 } else { 20 })
}

/// A compile running macros in a fresh cache stops after this long.
const MACRO_TIMEOUT: Duration = Duration::from_secs(300);

fn program(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/programs").join(name)
}

/// All of `stream`, read on a thread of its own.
fn drain(mut stream: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stream.read_to_end(&mut bytes);
        bytes
    })
}

/// The output of `cmd`, which fails the test with `what` when it runs longer than `limit`.
fn output(cmd: &mut Command, what: &str, limit: Duration) -> Output {
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect(what);
    let stdout = drain(child.stdout.take().expect("piped stdout"));
    let stderr = drain(child.stderr.take().expect("piped stderr"));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect(what) {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("timeout ({what})");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Output { status, stdout: stdout.join().expect(what), stderr: stderr.join().expect(what) }
}

/// What the executable `scivolo-aot` builds with `args` into `bin` prints when run with `run`.
fn build_and_run(args: &[&str], bin: &Path, run: &[&str]) -> String {
    build_with(Command::new(env!("CARGO_BIN_EXE_scivolo-aot")).args(args), bin, timeout());
    run_bin(bin, run)
}

/// Builds the executable `bin` with `compile`, stopping it after `limit`.
fn build_with(compile: &mut Command, bin: &Path, limit: Duration) {
    let out = output(compile.arg("-o").arg(bin), "compile", limit);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// What the executable `bin` prints when run with `run`.
fn run_bin(bin: &Path, run: &[&str]) -> String {
    let out = output(Command::new(bin).args(run), "run", timeout());
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Checks the output of the executable built from the sources in `tests/aot/name` with `args`,
/// compiled in a cache of its own without compiled sources, so that their macro calls expand.
fn check_expanded(name: &str, args: &[&str]) {
    check_expanded_in(name, name, args);
}

/// `check_expanded` with the cache and the executable in directory `work` of the tests' one.
fn check_expanded_in(work: &str, name: &str, args: &[&str]) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot").join(name);
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-macros").join(work);
    let cache = tmp.join("cache");
    let _ = std::fs::remove_dir_all(cache.join("aot-units"));
    let images = Path::new(env!("CARGO_TARGET_TMPDIR")).join("images");
    libimage::cache::share_images(&images, &cache);
    let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    compile.env("SCIVOLO_CACHE", &cache).args(args).arg(&dir);
    build_with(&mut compile, &tmp.join(name), MACRO_TIMEOUT);
    libimage::cache::share_images(&cache, &images);
    let out = run_bin(&tmp.join(name), &[]);
    assert_eq!(out, std::fs::read_to_string(dir.join(format!("{name}.check"))).expect("the .check file"));
}

#[test]
fn macro_calls_of_a_library_jar_expand() {
    let jar = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/macros/lib/macros.jar");
    check_expanded("macros", &["--cp", &jar.to_string_lossy()]);
}

/// Three files, each calling macros of the one before, one of them in a macro implementation,
/// and one whose class extends a trait of the second (#1500), print what Scala Native's executable
/// of dotty's three runs prints (#1138).
#[test]
fn macros_called_in_their_run_expand_in_later_runs() {
    check_expanded("samerunmacro", &[]);
}

#[test]
fn circe_codec_derives_through_its_macros() {
    let deps = ["io.circe:circe-parser_native0.5_3:0.14.10", "io.circe:circe-generic_native0.5_3:0.14.10"];
    if !in_cache(&deps) && std::env::var_os("CI").is_none() {
        eprintln!("skipped: Circe 0.14.10 is not in the cache");
        return;
    }
    check_expanded("circe", &[]);
}

#[test]
fn ujson_and_pprint_run() {
    let deps = ["com.lihaoyi:ujson_native0.5_3:4.4.3", "com.lihaoyi:pprint_native0.5_3:0.9.6"];
    if !in_cache(&deps) && std::env::var_os("CI").is_none() {
        eprintln!("skipped: ujson 4.4.3 or pprint 0.9.6 is not in the cache");
        return;
    }
    check_expanded("ujson", &[]);
    check_expanded("pprint", &[]);
    check_expanded("Lh24pprint", &[]);
}

#[test]
fn upickle_derives_through_its_macros() {
    if !in_cache(&["com.lihaoyi:upickle_native0.5_3:4.4.3"]) && std::env::var_os("CI").is_none() {
        eprintln!("skipped: upickle 4.4.3 is not in the cache");
        return;
    }
    check_expanded("Lh24upickle", &[]);
}

#[test]
fn oslib_file_operations_and_processes_run() {
    if !in_cache(&["com.lihaoyi:os-lib_native0.5_3:0.11.9-M8"]) && std::env::var_os("CI").is_none() {
        eprintln!("skipped: os-lib 0.11.9-M8 is not in the cache");
        return;
    }
    check_expanded("oslib", &[]);
    check_expanded("osproc", &[]);
    check_expanded("Lh24oslib", &[]);
}

#[test]
fn sourcecode_macros_expand() {
    if !in_cache(&["com.lihaoyi:sourcecode_native0.5_3:0.4.4"]) && std::env::var_os("CI").is_none() {
        eprintln!("skipped: sourcecode 0.4.4 is not in the cache");
        return;
    }
    check_expanded("sourcecode", &[]);
}

#[test]
fn munit_links_with_scala_natives_test_interface() {
    if !in_cache(&["org.scalameta:munit_native0.5_3:1.3.6"]) && std::env::var_os("CI").is_none() {
        eprintln!("skipped: MUnit 1.3.6 is not in the cache");
        return;
    }
    check_expanded("testinterface", &[]);
}

#[test]
fn izumi_reflect_tag_expands_with_its_quirk() {
    if !in_cache(&["dev.zio:izumi-reflect_native0.5_3:3.0.11"]) && std::env::var_os("CI").is_none() {
        eprintln!("skipped: izumi-reflect 3.0.11 is not in the cache");
        return;
    }
    check_expanded("izumi", &[]);
}

/// Whether scivolo-fetch finds `coordinates` without going online; says why on stderr if not
/// because scivolo-fetch does not run.
fn in_cache(coordinates: &[&str]) -> bool {
    let deps = coordinates.iter().map(|&c| c.to_owned()).collect();
    let wanted = libs::deps::Libraries { deps, repositories: Vec::new() };
    libs::deps::in_cache(&wanted, libs::deps::Platform::Native)
        .inspect_err(|e| eprintln!("{e}"))
        .unwrap_or(false)
}

/// What the executable built from method `entry` of test program `name` prints for `arg`.
fn run(name: &str, entry: &str, arg: &str) -> String {
    let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot").join(name);
    let cp = program(name).to_string_lossy().into_owned();
    build_and_run(&["--cp", &cp, "--entry", entry], &bin, &[arg])
}

/// What the executable built from Scala Native's NIR of test program `name`, main class `name`,
/// prints.
fn run_main(name: &str) -> String {
    let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-main").join(name);
    let cp = program(name).to_string_lossy().into_owned();
    build_and_run(&["--cp", &cp, name], &bin, &[])
}

#[test]
fn scala_natives_nir_runs_through_its_main_class() {
    assert_eq!(run_main("linktime"), check("linktime"));
    assert_eq!(run_main("nullrecv"), check("nullrecv"));
}

fn check(name: &str) -> String {
    std::fs::read_to_string(program(name).join(format!("{name}.check"))).expect("the .check file")
}

/// Builds the sources in `tests/aot/name` with main class `name`; returns their directory and the
/// executable.
fn build_sources(name: &str) -> (PathBuf, PathBuf) {
    build_sources_with(name, &[])
}

/// `build_sources` with the options `args`, into a directory of its own if there are any.
fn build_sources_with(name: &str, args: &[&str]) -> (PathBuf, PathBuf) {
    let work = if args.is_empty() { "aot-src" } else { "aot-src-options" };
    build_sources_by(Command::new(env!("CARGO_BIN_EXE_scivolo-aot")).args(args), work, name)
}

/// `build_sources` run by `compile`, into directory `work`.
fn build_sources_by(compile: &mut Command, work: &str, name: &str) -> (PathBuf, PathBuf) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot").join(name);
    let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join(work).join(name);
    build_with(compile.args(["--main", name]).arg(&dir), &bin, timeout());
    (dir, bin)
}

#[test]
fn sources_referring_to_each_other_build_into_one_executable() {
    let (dir, bin) = build_sources("mutual");
    let expected = std::fs::read_to_string(dir.join("mutual.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn static_initializers_run_before_main() {
    assert_eq!(run_main("staticinit"), check("staticinit"));
    let (dir, bin) = build_sources("statics");
    let expected = std::fs::read_to_string(dir.join("statics.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

/// Builds in the default debug mode, with `--mode`, with `//> using nativeMode "release-fast"`
/// and with `--mode` overriding that directive; the `.check` files hold Scala Native's output.
#[test]
fn linktime_debug_and_release_mode_follow_the_build_mode() {
    let (debug, release) = ("debug=true release=false\n", "debug=false release=true\n");
    let (dir, bin) = build_sources("linktimemode");
    let expected = std::fs::read_to_string(dir.join("linktimemode.check")).expect("the .check file");
    assert_eq!((run_bin(&bin, &[]).as_str(), expected.as_str()), (debug, debug));
    let (_, bin) = build_sources_with("linktimemode", &["--mode", "release-fast"]);
    assert_eq!(run_bin(&bin, &[]), release);

    let (dir, bin) = build_sources("linktimerelease");
    let expected = std::fs::read_to_string(dir.join("linktimerelease.check")).expect("the .check file");
    assert_eq!((run_bin(&bin, &[]).as_str(), expected.as_str()), (release, release));
    let (_, bin) = build_sources_with("linktimerelease", &["--mode", "debug"]);
    assert_eq!(run_bin(&bin, &[]), debug);
}

/// Without `--mode` and `//> using nativeMode`, `SCALANATIVE_MODE` sets the build mode, as with
/// Scala Native; the directive overrides it.
#[test]
fn linktime_mode_defaults_to_scalanative_mode() {
    let (debug, release) = ("debug=true release=false\n", "debug=false release=true\n");
    let aot = || Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    let (_, bin) =
        build_sources_by(aot().env("SCALANATIVE_MODE", "release-size"), "aot-src-env", "linktimemode");
    assert_eq!(run_bin(&bin, &[]), release);
    let (_, bin) = build_sources_by(aot().env("SCALANATIVE_MODE", ""), "aot-src-env", "linktimemode");
    assert_eq!(run_bin(&bin, &[]), debug);
    let (_, bin) = build_sources_by(aot().env("SCALANATIVE_MODE", "debug"), "aot-src-env", "linktimerelease");
    assert_eq!(run_bin(&bin, &[]), release);
}

#[test]
fn extern_runtime_overloads_convert_their_arguments_as_their_bodies() {
    let (dir, bin) = build_sources("externoverloads");
    let expected = std::fs::read_to_string(dir.join("externoverloads.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn uuids_and_secure_randoms_read_the_os() {
    let (dir, bin) = build_sources("securerandom");
    let expected = std::fs::read_to_string(dir.join("securerandom.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn the_unwind_procedure_name_lookup_links() {
    let (dir, bin) = build_sources("unwindprocname");
    let expected = std::fs::read_to_string(dir.join("unwindprocname.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn stackalloc_allocates_at_least_its_computed_size() {
    let (dir, bin) = build_sources("stackallocsizes");
    let expected = std::fs::read_to_string(dir.join("stackallocsizes.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn c_structs_and_arrays_keep_the_memory_they_point_into() {
    let (dir, bin) = build_sources("structkept");
    let expected = std::fs::read_to_string(dir.join("structkept.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn struct_values_are_built_passed_and_read() {
    assert_eq!(run_main("structvalue"), check("structvalue"));
    let (dir, bin) = build_sources("structvalues");
    let expected = std::fs::read_to_string(dir.join("structvalues.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
    assert_eq!(run_bin(&bin, &["other"]), "9\n10 20\n6 3\nfalse -7 -7.0 9.0\n");
}

/// Builds the program `name` of tests/aot in every mode and compares its output with its `.check`.
fn check_in_every_mode(name: &str) {
    for mode in ["debug", "release-size", "release-fast", "release-full"] {
        let (dir, bin) = build_sources_with(name, &["--mode", mode]);
        let check = dir.join(format!("{name}.check"));
        let expected = std::fs::read_to_string(check).expect("the .check file");
        assert_eq!(run_bin(&bin, &[]), expected, "{mode}");
    }
}

#[test]
fn optimized_programs_keep_their_meaning() {
    check_in_every_mode("optimized");
    check_in_every_mode("inlined");
    check_in_every_mode("boxes");
    check_in_every_mode("nulls");
    check_in_every_mode("early");
    check_in_every_mode("objects");
    check_in_every_mode("known");
    check_in_every_mode("addresses");
}

/// Conditionals that choose a value, which release builds compile without a jump (#1105).
#[test]
fn conditionals_choose_values_in_every_mode() {
    check_in_every_mode("choices");
}

/// Conditions of several parts, which release builds branch on one by one (#1105).
#[test]
fn parts_of_conditions_run_in_order_and_decide() {
    check_in_every_mode("conditions");
}

/// Lazy values of local traits that use values of the enclosing method are computed once (#1137).
#[test]
fn lazy_values_of_local_traits_are_computed_once() {
    check_in_every_mode("traitlazies");
}

/// Overrides of methods of local traits that use values of the enclosing method are called (#1144).
#[test]
fn overridden_methods_of_local_traits_are_overridden() {
    check_in_every_mode("traitoverrides");
}

/// Methods of local traits that capture values beside overloads, a `@targetName` and a generic
/// method they override (#1273).
#[test]
fn methods_of_local_traits_keep_their_signature_beside_overloads() {
    check_in_every_mode("liftedoverloads");
}

/// Local classes and traits in methods of local traits that use the enclosing instance or call
/// local methods lifted into an enclosing local trait (#1139).
#[test]
fn classes_in_local_traits_reach_enclosing_instances() {
    check_in_every_mode("nestedlocaltraits");
}

/// Type tests whose result release builds know, and negated conditions (#1105).
#[test]
fn type_tests_with_a_known_result() {
    check_in_every_mode("typetests");
}

#[test]
fn methods_of_a_null_object_throw() {
    check_in_every_mode("nullobject");
}

#[test]
fn interface_calls_and_modules_keep_their_meaning() {
    check_in_every_mode("dispatch");
    let options = ["--mode", "release-full", "--no-multithreading"];
    let (dir, bin) = build_sources_with("dispatch", &options);
    let expected = std::fs::read_to_string(dir.join("dispatch.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &["single"]), expected, "{options:?}");
}

#[test]
fn c_string_literals_end_in_a_nul_byte() {
    let (dir, bin) = build_sources("cstrings");
    let expected = std::fs::read_to_string(dir.join("cstrings.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

/// Runs the program with a heap of at most 200 MB, half of what each of its loops allocates.
#[test]
fn stackalloc_memory_is_scanned_and_released() {
    let (dir, bin) = build_sources("stackallocs");
    let expected = std::fs::read_to_string(dir.join("stackallocs.check")).expect("the .check file");
    let out = output(Command::new(bin).env("GC_MAXIMUM_HEAP_SIZE", "209715200"), "run", timeout());
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{}", String::from_utf8_lossy(&out.stderr));
}

/// `synchronized` on `null` throws, with and without multithreading.
#[test]
fn synchronized_on_null_throws() {
    let (dir, bin) = build_sources("syncnull");
    let expected = std::fs::read_to_string(dir.join("syncnull.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
    assert_eq!(run_bin(&bin, &["threads"]), format!("npe\n{expected}10\n"));
    let (_, bin) = build_sources_with("syncnull", &["--no-multithreading"]);
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn synchronized_evaluates_its_receiver_once() {
    let (dir, bin) = build_sources("synconce");
    let expected = std::fs::read_to_string(dir.join("synconce.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

/// Runs the program with a heap of 8 MB, with and without multithreading.
#[test]
fn an_exhausted_heap_throws_out_of_memory_error() {
    for options in [&[][..], &["--no-multithreading"][..]] {
        let (dir, bin) = build_sources_with("outofmemory", options);
        let expected = std::fs::read_to_string(dir.join("outofmemory.check")).expect("the .check file");
        let mut run = Command::new(bin);
        run.env("GC_INITIAL_HEAP_SIZE", "8M").env("GC_MAXIMUM_HEAP_SIZE", "8M");
        let out = output(&mut run, "run", timeout());
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            expected,
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// Runs the program with a heap of at most 12 MB, the size of two of its arrays.
#[test]
fn dead_large_arrays_are_collected() {
    let (_, bin) = build_sources("largearrays");
    let mut run = Command::new(bin);
    run.env("GC_INITIAL_HEAP_SIZE", "4M").env("GC_MAXIMUM_HEAP_SIZE", "12M");
    let out = output(&mut run, "run", timeout());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "10\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// Builds the program with an initial heap of 3 MB and at most 12 MB, too small for the 16 MB it
/// keeps, then runs it without and with the environment variables that override them.
#[test]
fn heap_sizes_built_in_apply_unless_their_variables_are_set() {
    let options = ["--gc-initial-heap-size", "3M", "--gc-max-heap-size", "12M"];
    let (_, bin) = build_sources_with("gcconfig", &options);
    let mut run = Command::new(&bin);
    let out =
        output(run.env_remove("GC_INITIAL_HEAP_SIZE").env_remove("GC_MAXIMUM_HEAP_SIZE"), "run", timeout());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout, "3145728\n12582912\n", "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!out.status.success());

    let mut run = Command::new(&bin);
    run.env_remove("GC_INITIAL_HEAP_SIZE").env("GC_MAXIMUM_HEAP_SIZE", "64M");
    let out = output(&mut run, "run", timeout());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout, "3145728\n67108864\n16777216\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// Runs the program with a heap of 8 MB: an allocation outside Scala code stops the program.
#[test]
fn an_exhausted_heap_stops_an_allocation_outside_scala_code() {
    let (_, bin) = build_sources("stackallocoom");
    let mut run = Command::new(bin);
    run.env("GC_INITIAL_HEAP_SIZE", "8M").env("GC_MAXIMUM_HEAP_SIZE", "8M");
    let out = output(&mut run, "run", timeout());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && out.stdout.is_empty(), "{stderr}");
    assert!(stderr.contains("Out of heap space allocation"), "{stderr}");
}

#[test]
fn functions_called_by_c_throw_allocate_and_overflow() {
    let (dir, bin) = build_sources("callbackthrow");
    let expected = std::fs::read_to_string(dir.join("callbackthrow.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn library_methods_of_the_overlay_apply() {
    let res = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/overlay/res");
    let (dir, bin) = build_sources_with("overlay", &["--cp", &res.to_string_lossy()]);
    let expected = std::fs::read_to_string(dir.join("overlay.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn a_throwing_static_initializer_ends_the_program_before_main() {
    let (_, bin) = build_sources("staticthrow");
    let out = output(&mut Command::new(bin), "run", timeout());
    assert_eq!((out.status.code(), &out.stdout[..]), (Some(1), &b""[..]));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.starts_with("Exception in thread \"main\" java.lang.RuntimeException: bad\n"), "{stderr}");
}

/// Runs a function with a structural call on the path without it, then on the path with it.
#[test]
fn a_structural_call_calls_the_method_when_it_runs() {
    let (dir, bin) = build_sources("structuralcall");
    let expected = std::fs::read_to_string(dir.join("structuralcall.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
    assert_eq!(run_bin(&bin, &["call"]), "before\n3\n");
}

/// Structural calls of inherited, overloaded and `Unit` methods with boxed primitives, of a
/// method the class lacks (NoSuchMethodException) and of `null`, as Scala Native runs them.
#[test]
fn structural_calls_box_overload_and_throw() {
    let (dir, bin) = build_sources("structuralcalls");
    let expected = std::fs::read_to_string(dir.join("structuralcalls.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn sources_use_a_dependency_from_the_cache() {
    if !in_cache(&["com.lihaoyi:geny_native0.5_3:1.1.0"]) {
        eprintln!("skipped: geny 1.1.0 is not in the cache");
        return;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/deps");
    let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-src").join("deps");
    let out = build_and_run(&[&dir.to_string_lossy()], &bin, &[]);
    assert_eq!(out, std::fs::read_to_string(dir.join("deps.check")).expect("the .check file"));
}

#[test]
fn fib_runs_as_executable() {
    assert_eq!(run("fib", "fibo", "25"), "75025\n");
}

#[test]
fn negative_literals_and_overflowing_division() {
    assert_eq!(run("intops", "calc", "20"), check("intops"));
}

#[test]
fn virtual_and_trait_dispatch_type_tests_and_modules() {
    assert_eq!(run("dispatch", "run", "20"), check("dispatch"));
}

#[test]
fn version_option_prints_the_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_scivolo-aot")).arg("--version").output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout), format!("scivolo-aot {}\n", version::VERSION));
}
