//! Executables with threads, and the single-threaded ones of `--no-multithreading`.

use crate::{build_sources_with, check, check_expanded_in, output, run_main, timeout};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Output};

const SINGLE_THREADED: &str = "--no-multithreading";
/// The options of a debug and a release build, which allocate in different ways.
const DEBUG_AND_RELEASE: [&[&str]; 2] = [&[], &["--mode", "release-full"]];
/// A heap of 2 MB, in which collections run while the threads of a program run.
const SMALL_HEAP: &str = "2M";
/// A heap of 4 MB for `gcthreads`, whose four threads keep up to 1.5 MB alive between them: each
/// its kept lists and the list it builds, and the previous one while a register still holds it.
const GCTHREADS_HEAP: &str = "4M";
/// A heap of 4 MB for `errnothreads`, whose three allocating threads keep up to six lists of
/// 10 000 nodes alive: each the list it builds and the previous one while a register still holds
/// it.
const ERRNOTHREADS_HEAP: &str = "4M";
/// A heap of 4 MB for `blocked`, whose main thread keeps up to two lists of 20 000 nodes alive:
/// the one it builds and the previous one while a register still holds it.
const BLOCKED_HEAP: &str = "4M";
/// A heap of 4 MB for `virtualthreads`, whose 32 virtual threads keep up to 1.5 MB alive.
const VIRTUAL_THREADS_HEAP: &str = "4M";
/// A heap of 64 MB for `vparkmany`'s 10 000 virtual threads, which Scala Native cannot run in 32 MB.
const MANY_VIRTUAL_THREADS_HEAP: &str = "64M";
/// Runs of `virtualfault`, whose stack is a new mapping each run.
const VIRTUAL_FAULT_RUNS: usize = 3;
/// Runs of `vmodulerace`, each about 0.5 s.
const MODULE_RACE_RUNS: usize = 10;
const SIGSEGV: i32 = 11;
pub const SIGABRT: i32 = 6;
#[cfg(target_os = "macos")]
const SIGBUS: i32 = 10;
#[cfg(not(target_os = "macos"))]
const SIGBUS: i32 = 7;

/// Builds `tests/aot/name` and runs it with `args` and a heap of `heap` bytes; returns its output
/// and its `.check` file.
fn run_with_heap(name: &str, args: &[&str], heap: &str) -> (Output, String) {
    run_built_with_heap((name, &[]), args, heap)
}

/// As `run_with_heap`, with `name` built with `options`.
fn run_built_with_heap((name, options): (&str, &[&str]), args: &[&str], heap: &str) -> (Output, String) {
    let (dir, bin) = build_sources_with(name, options);
    let expected = std::fs::read_to_string(dir.join(format!("{name}.check"))).unwrap_or_default();
    let mut run = Command::new(bin);
    run.args(args).env("GC_INITIAL_HEAP_SIZE", heap).env("GC_MAXIMUM_HEAP_SIZE", heap);
    (output(&mut run, "run", timeout()), expected)
}

/// Checks the output of `tests/aot/name` with a heap of `heap` bytes against its `.check` file;
/// returns its stderr.
fn check_with_heap(name: &str, heap: &str) -> String {
    check_built_with_heap(name, &[], heap)
}

/// As `check_with_heap`, with `name` built with `options`.
fn check_built_with_heap(name: &str, options: &[&str], heap: &str) -> String {
    let (out, expected) = run_built_with_heap((name, options), &[], heap);
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{stderr}");
    assert!(out.status.success(), "{}: {stderr}", out.status);
    stderr
}

/// Checks the output of `tests/aot/name` with a small heap against its `.check` file; returns
/// its stderr.
fn check_small_heap(name: &str) -> String {
    check_with_heap(name, SMALL_HEAP)
}

#[test]
fn monitors_lock_wait_and_outlive_collections() {
    check_small_heap("monitors");
}

/// Asserts that `stderr` is `collections: N` with more than ten collections.
fn assert_collections(stderr: &str) {
    let count = stderr.trim().strip_prefix("collections: ").and_then(|n| n.parse::<u64>().ok());
    assert!(count.is_some_and(|n| n > 10), "{stderr}");
}

#[test]
fn threads_allocate_and_lock_while_collections_run() {
    for options in DEBUG_AND_RELEASE {
        assert_collections(&check_built_with_heap("gcthreads", options, GCTHREADS_HEAP));
    }
}

#[test]
fn threads_blocked_in_sleep_wait_and_read_let_collections_run() {
    check_with_heap("blocked", BLOCKED_HEAP);
}

#[test]
fn errno_of_a_blocking_call_outlives_collections() {
    check_with_heap("errnothreads", ERRNOTHREADS_HEAP);
}

#[test]
fn threads_overflow_their_stacks_also_small_ones() {
    check_small_heap("threadoverflow");
}

#[test]
fn threads_take_their_own_stack_traces_at_once() {
    check_small_heap("tracethreads");
}

#[test]
fn an_uncaught_exception_on_a_thread_prints_its_trace() {
    let stderr = check_small_heap("uncaught");
    let lines: Vec<&str> = stderr.lines().take(2).collect();
    assert_eq!(
        lines,
        [
            "Exception in thread \"Thread-1\" java.lang.RuntimeException: boom",
            "\tat uncaught$package$.fail(uncaught.scala:3)"
        ],
        "{stderr}"
    );
}

#[test]
fn threads_c_created_call_scala_while_collections_run() {
    check_small_heap("foreignthreads");
}

#[test]
fn a_thread_c_created_releases_its_thread_when_it_ends() {
    check_small_heap("foreignexit");
}

#[test]
fn a_thread_c_created_calls_scala_again_from_a_destructor() {
    check_small_heap("foreigndestructor");
}

#[test]
fn a_callback_during_a_blocking_call_runs_managed() {
    assert_collections(&check_small_heap("blockingcallback"));
}

#[test]
fn a_callback_that_throws_lets_ended_threads_go() {
    check_small_heap("throwrelease");
}

#[test]
fn the_first_thread_c_created_calls_scala() {
    check_small_heap("foreignfirst");
}

#[test]
fn threads_c_created_with_large_stacks_end_unrooted() {
    check_small_heap("foreignstacks");
}

#[test]
fn a_thread_c_created_catches_its_stack_overflow() {
    check_small_heap("foreignoverflow");
}

#[test]
fn threads_c_created_nest_blocking_and_plain_callbacks() {
    check_small_heap("foreignnested");
}

#[test]
fn many_detached_threads_c_created_call_scala() {
    check_small_heap("foreignchurn");
}

/// An exception that leaves the Scala code a thread C created runs ends the process.
#[test]
fn an_exception_out_of_a_thread_c_created_ends_the_process() {
    let (out, _) = run_with_heap("foreignuncaught", &[], SMALL_HEAP);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.signal(), Some(SIGABRT), "{}: {stderr}", out.status);
    assert!(
        stderr.starts_with("ScalaNative Fatal Error: Unhandled exception escaping native callback"),
        "{stderr}"
    );
}

#[test]
fn threads_wait_for_the_construction_of_an_object_and_see_its_failure() {
    check_small_heap("moduleinit");
}

/// A waiter of an object another thread constructs is `WAITING` and keeps its interrupt status.
#[test]
fn a_thread_waiting_for_an_object_is_waiting() {
    assert_eq!(run_main("modulewait"), check("modulewait"));
}

#[test]
fn constructors_reenter_their_object_and_allocate_while_raced() {
    check_small_heap("modulechain");
}

#[test]
fn volatile_accesses_are_sequentially_consistent() {
    check_small_heap("volatile");
}

#[test]
fn volatile_fields_of_each_type_are_published() {
    check_small_heap("volatiletypes");
}

#[test]
fn a_virtual_thread_parks_and_resumes() {
    check_small_heap("virtualpark");
}

/// Fails without the reload of the thread's state after a continuation's switch of stacks, and
/// without the bounds of the carriers' own stacks for the collector.
#[test]
fn virtual_threads_resume_on_other_carriers_while_collections_run() {
    assert_collections(&check_with_heap("virtualthreads", VIRTUAL_THREADS_HEAP));
}

/// Fails with the margin of a thread's stack on a continuation's (256 KB of 1 MB).
#[test]
fn a_virtual_thread_recurses_as_deep_as_in_scala_native() {
    check_small_heap("virtualdepth");
}

/// Fails with the overflow window of a thread's stack on a continuation's, which reaches 1 MB
/// below it: the program then stops as an overflow in C code, with exit status 1.
#[test]
fn a_fault_below_a_virtual_threads_stack_is_no_overflow() {
    for _ in 0..VIRTUAL_FAULT_RUNS {
        let (out, _) = run_with_heap("virtualfault", &[], SMALL_HEAP);
        let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(matches!(out.status.signal(), Some(SIGSEGV | SIGBUS)), "{}: {stdout}{stderr}", out.status);
    }
}

#[test]
fn a_virtual_thread_takes_its_stack_trace() {
    check_small_heap("virtualtrace");
}

#[test]
fn virtual_threads_resume_on_other_carriers_through_a_thousand_collections() {
    for options in DEBUG_AND_RELEASE {
        let stderr = check_built_with_heap("vstress", options, VIRTUAL_THREADS_HEAP);
        let count = stderr.trim().strip_prefix("collections: ").and_then(|n| n.parse::<u64>().ok());
        assert!(count.is_some_and(|n| n >= 1000), "{options:?}: {stderr}");
    }
}

/// Parks 10 000 virtual threads at once, whose stacks are 20 000 mappings on Linux.
#[test]
fn ten_thousand_virtual_threads_park_at_once() {
    check_with_heap("vparkmany", MANY_VIRTUAL_THREADS_HEAP);
}

/// Fails unless a virtual thread is pinned while it constructs an object or waits for its
/// construction: `module_load.c` then stops on an assertion, or a waiter resumes on another
/// carrier with the state of the first.
#[test]
fn virtual_threads_wait_for_an_object_whose_constructor_parks() {
    check_small_heap("modulepark");
}

/// Fails unless a virtual thread is pinned while it waits for an object's construction: where its
/// carrier runs it outside its continuation (an uncaught exception handler), it suspends to a
/// boundary that does not enclose it and the program stops.
#[test]
fn virtual_threads_wait_for_an_object_also_outside_their_continuation() {
    check_small_heap("vmodulewait");
}

/// Fails unless a virtual thread waits for an object's construction outside Scala Native's
/// `Object.wait`, which shows it `WAITING`.
#[test]
fn virtual_threads_wait_for_objects_runnable_and_see_failures() {
    check_small_heap("vmodulespin");
}

/// Without the wait outside `Object.wait`, about 1 of 300 runs hangs or overflows its stack
/// waiting for the runtime's own objects (#1043).
#[test]
fn many_virtual_threads_wait_for_an_object_while_the_runtime_constructs_its_own() {
    for _ in 0..MODULE_RACE_RUNS {
        check_with_heap("vmodulerace", VIRTUAL_THREADS_HEAP);
    }
}

/// The program ends with `main`, or with `System.exit`'s code, while virtual threads park, sleep,
/// yield and compute.
#[test]
fn a_program_ends_while_its_virtual_threads_run() {
    check_small_heap("virtualexit");
    let (out, expected) = run_with_heap("virtualexit", &["7"], SMALL_HEAP);
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
    assert_eq!(out.status.code(), Some(7), "{}", String::from_utf8_lossy(&out.stderr));
}

/// The `.check` file holds Scala Native's output.
#[test]
fn the_scheduler_is_told_of_blocking_calls_in_virtual_threads() {
    check_small_heap("virtualblocking");
}

/// Hangs unless the scheduler starts a carrier for each that a yielding virtual thread holds.
#[test]
fn a_virtual_thread_runs_while_more_than_the_processors_yield() {
    check_small_heap("virtualyield");
}

#[test]
fn one_shot_continuations_suspend_and_resume() {
    check_small_heap("oneshot");
}

/// `--no-multithreading` keeps the refusal of continuations: a boundary names them as unsupported.
#[test]
fn a_single_threaded_executable_refuses_continuations() {
    let (_, bin) = build_sources_with("oneshot", &[SINGLE_THREADED]);
    let out = output(&mut Command::new(bin), "run", timeout());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "false\n", "{stderr}");
    assert!(stderr.contains("UnsupportedFeature.continuations: continuations are not supported"), "{stderr}");
    assert_eq!(out.status.signal(), Some(SIGABRT), "{}: {stderr}", out.status);
}

/// A fault or a SIGSEGV the handler does not own ends the process with its signal.
#[test]
fn a_fault_that_is_no_overflow_ends_the_process() {
    for on in ["main", "thread", "raise"] {
        let (out, _) = run_with_heap("threadfault", &[on], SMALL_HEAP);
        let signal = out.status.signal();
        assert!(matches!(signal, Some(SIGSEGV | SIGBUS)), "{on}: {}", out.status);
    }
}

/// Runs the program with a heap of at most 200 MB, half of what each of its loops allocates.
#[test]
fn stackalloc_memory_is_aligned_scanned_and_released_without_lock_words() {
    let (dir, bin) = build_sources_with("stackallocs", &[SINGLE_THREADED]);
    let expected = std::fs::read_to_string(dir.join("stackallocs.check")).expect("the .check file");
    let out = output(Command::new(bin).env("GC_MAXIMUM_HEAP_SIZE", "209715200"), "run", timeout());
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{}", String::from_utf8_lossy(&out.stderr));
}

/// The macros run in a VM inside the compiler, whose objects have no lock word, as those of the
/// executable.
#[test]
fn macros_expand_for_a_single_threaded_executable() {
    let jar = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/macros/lib/macros.jar");
    check_expanded_in("macros-single-threaded", "macros", &["--cp", &jar.to_string_lossy(), SINGLE_THREADED]);
}

/// `--no-multithreading` keeps the refusal of threads: `Thread.start` aborts the program.
#[test]
fn a_single_threaded_executable_refuses_threads() {
    let (_, bin) = build_sources_with("uncaught", &[SINGLE_THREADED]);
    let out = output(&mut Command::new(bin), "run", timeout());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("threads are not supported in executables"), "{stderr}");
    assert_eq!(out.status.signal(), Some(SIGABRT), "{}: {stderr}", out.status);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "", "{stderr}");
}
