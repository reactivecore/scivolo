//! Tasks of a compiler run on a fixed number of worker threads (ADR 0147).

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The stack of a worker thread, and of the thread the repl types and runs a line on; only the
/// pages deep recursion touches are committed.
pub const WORKER_STACK: usize = 1 << 30;

/// The number of threads a run uses where no option gives one, as dotty's
/// `-Ybackend-parallelism`.
pub const DEFAULT_THREADS: usize = 1;

/// The outcome of one task: its result or the payload of its panic.
type Outcome<T> = Result<T, Box<dyn Any + Send>>;

/// Runs `task` on each index of `0..tasks` and returns the results in index order.
///
/// With `threads` 1, or at most one task, the tasks run inline on the calling thread, one after
/// the other. Otherwise `threads` workers (no more than there are tasks) take the next index
/// from a shared counter until none is left, on scoped threads with `WORKER_STACK` each.
///
/// A task that panics does not stop the others, on any number of threads; once all have run,
/// the panic of the first such task in index order is raised again on the calling thread. A
/// refusal is a result like any other: of `Result`s, `collect` into `Result<Vec<_>, _>` gives the
/// first refusal in index order.
pub fn run_indexed<T: Send>(threads: usize, tasks: usize, task: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let run = |i: usize| catch_unwind(AssertUnwindSafe(|| task(i)));
    let outcomes = match threads <= 1 || tasks <= 1 {
        true => (0..tasks).map(run).collect(),
        false => on_workers(threads, tasks, run),
    };
    outcomes.into_iter().map(|o| o.unwrap_or_else(|p| resume_unwind(p))).collect()
}

/// Runs `run` on each index of `0..tasks` on `threads` scoped workers and returns the outcomes
/// in index order.
fn on_workers<T: Send>(
    threads: usize,
    tasks: usize,
    run: impl Fn(usize) -> Outcome<T> + Sync,
) -> Vec<Outcome<T>> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done: Vec<(usize, Outcome<T>)> = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= tasks {
                return done;
            }
            done.push((i, run(i)));
        }
    };
    let finished: Vec<Vec<(usize, Outcome<T>)>> = std::thread::scope(|scope| {
        let spawn = |_| {
            let builder = std::thread::Builder::new().stack_size(WORKER_STACK);
            builder.spawn_scoped(scope, work).expect("spawning a worker thread")
        };
        let workers: Vec<_> = (0..threads.min(tasks)).map(spawn).collect();
        workers.into_iter().map(|w| w.join().unwrap_or_else(|p| resume_unwind(p))).collect()
    });

    let mut slots: Vec<Option<Outcome<T>>> = (0..tasks).map(|_| None).collect();
    for (i, outcome) in finished.into_iter().flatten() {
        slots[i] = Some(outcome);
    }
    slots.into_iter().map(|slot| slot.expect("every task ran")).collect()
}

#[cfg(test)]
mod tests {
    use super::run_indexed;
    use std::panic::catch_unwind;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn results_in_index_order() {
        for threads in [1, 2, 8, 100] {
            let squares = run_indexed(threads, 50, |i| i * i);
            assert_eq!(squares, (0..50).map(|i| i * i).collect::<Vec<_>>(), "{threads} threads");
        }
        assert!(run_indexed(8, 0, |i| i).is_empty());
    }

    #[test]
    fn first_refusal_in_index_order() {
        for threads in [1, 2, 8] {
            let refused = |i: usize| if i % 7 == 3 { Err(format!("task {i}")) } else { Ok(i) };
            let all: Result<Vec<usize>, String> = run_indexed(threads, 40, refused).into_iter().collect();
            assert_eq!(all, Err("task 3".to_owned()), "{threads} threads");
        }
    }

    #[test]
    fn first_panic_in_index_order() {
        for threads in [1, 2, 8] {
            let ran = AtomicUsize::new(0);
            let panicked = catch_unwind(|| {
                run_indexed(threads, 40, |i| {
                    ran.fetch_add(1, Ordering::Relaxed);
                    if i == 5 || i == 30 {
                        std::panic::panic_any(i);
                    }
                    i
                })
            });
            let payload = panicked.expect_err("a task panicked");
            assert_eq!(payload.downcast_ref::<usize>(), Some(&5), "{threads} threads");
            assert_eq!(ran.into_inner(), 40, "every task runs on {threads} threads");
        }
    }
}
