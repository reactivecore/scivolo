//! Executables built with `--multithreading`.

use crate::{build_sources_with, check_expanded_in, output, timeout};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Output};

const FLAG: &str = "--multithreading";
/// A heap of 2 MB, in which collections run while the threads of a program run.
const SMALL_HEAP: &str = "2M";
const SIGSEGV: i32 = 11;
#[cfg(target_os = "macos")]
const SIGBUS: i32 = 10;
#[cfg(not(target_os = "macos"))]
const SIGBUS: i32 = 7;

/// Builds `tests/aot/name` with the flag and runs it with `args` and a small heap; returns its
/// output and its `.check` file.
fn run_small_heap(name: &str, args: &[&str]) -> (Output, String) {
    let (dir, bin) = build_sources_with(name, &[FLAG]);
    let expected = std::fs::read_to_string(dir.join(format!("{name}.check"))).unwrap_or_default();
    let mut run = Command::new(bin);
    run.args(args).env("GC_INITIAL_HEAP_SIZE", SMALL_HEAP).env("GC_MAXIMUM_HEAP_SIZE", SMALL_HEAP);
    (output(&mut run, "run", timeout()), expected)
}

/// Checks the output of `tests/aot/name` with a small heap against its `.check` file; returns
/// its stderr.
fn check_small_heap(name: &str) -> String {
    let (out, expected) = run_small_heap(name, &[]);
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{stderr}");
    assert!(out.status.success(), "{}: {stderr}", out.status);
    stderr
}

#[test]
fn monitors_lock_wait_and_outlive_collections() {
    check_small_heap("monitors");
}

#[test]
fn threads_allocate_and_lock_while_collections_run() {
    let stderr = check_small_heap("gcthreads");
    let count = stderr.trim().strip_prefix("collections: ").and_then(|n| n.parse::<u64>().ok());
    assert!(count.is_some_and(|n| n > 10), "{stderr}");
}

#[test]
fn threads_blocked_in_sleep_wait_and_read_let_collections_run() {
    check_small_heap("blocked");
}

#[test]
fn errno_of_a_blocking_call_outlives_collections() {
    check_small_heap("errnothreads");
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

/// A fault the handler does not own ends the process with its signal; it once called the
/// previous action's null `sa_sigaction` and faulted again for ever.
#[test]
fn a_fault_that_is_no_overflow_ends_the_process() {
    for on in ["main", "thread"] {
        let (out, _) = run_small_heap("threadfault", &[on]);
        let signal = out.status.signal();
        assert!(matches!(signal, Some(SIGSEGV | SIGBUS)), "{on}: {}", out.status);
    }
}

/// Runs the program with a heap of at most 200 MB, half of what each of its loops allocates.
#[test]
fn stackalloc_memory_is_aligned_scanned_and_released_with_lock_words() {
    let (dir, bin) = build_sources_with("stackallocs", &[FLAG]);
    let expected = std::fs::read_to_string(dir.join("stackallocs.check")).expect("the .check file");
    let out = output(Command::new(bin).env("GC_MAXIMUM_HEAP_SIZE", "209715200"), "run", timeout());
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{}", String::from_utf8_lossy(&out.stderr));
}

/// The macros run in a VM inside the compiler, whose objects have no lock word.
#[test]
fn macros_expand_for_an_executable_with_lock_words() {
    let jar = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/macros/lib/macros.jar");
    check_expanded_in("macros-multithreading", "macros", &["--cp", &jar.to_string_lossy(), FLAG]);
}
