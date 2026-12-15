//! Executables built with `--multithreading`.

use crate::{build_sources_with, check_expanded_in, output, timeout};
use std::path::Path;
use std::process::Command;

const FLAG: &str = "--multithreading";
/// A heap of 256 MB from the start, in which the program collects only where it asks for it.
const HEAP: (&str, &str) = ("GC_INITIAL_HEAP_SIZE", "268435456");

// Temporary until #596 (polls for the collector): a collection while a second thread lives does
// not end, hence the heap.
#[test]
fn monitors_lock_wait_and_outlive_collections() {
    let (dir, bin) = build_sources_with("monitors", &[FLAG]);
    let expected = std::fs::read_to_string(dir.join("monitors.check")).expect("the .check file");
    let out = output(Command::new(bin).env(HEAP.0, HEAP.1), "run", timeout());
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{}", String::from_utf8_lossy(&out.stderr));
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
