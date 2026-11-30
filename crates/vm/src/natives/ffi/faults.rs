// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nativelib/src/main/resources/scala-native/stackOverflowGuards.h
//   nativelib/src/main/resources/scala-native/stackOverflowGuards.c

//! A fault handler that ignores faults the process sends itself (ADR 0150).

use libc::{c_int, c_void, siginfo_t};
use std::sync::OnceLock;

/// The fault signals the handler takes.
#[cfg(target_os = "macos")]
const FAULTS: [c_int; 2] = [libc::SIGSEGV, libc::SIGBUS];
/// The fault signals the handler takes.
#[cfg(not(target_os = "macos"))]
const FAULTS: [c_int; 1] = [libc::SIGSEGV];

/// The `si_code`s of a signal sent by `kill`, `raise` or `sigqueue`.
#[cfg(target_os = "linux")]
const SELF_SENT: [c_int; 3] = [libc::SI_USER, libc::SI_QUEUE, libc::SI_TKILL];
/// The `si_code`s of a signal sent by `kill`, `raise` or `sigqueue` (`<sys/signal.h>`).
#[cfg(not(target_os = "linux"))]
const SELF_SENT: [c_int; 2] = [0x10001, 0x10002];

/// The action of each signal of `FAULTS` before the handler was installed.
static PREVIOUS: [OnceLock<libc::sigaction>; FAULTS.len()] = [const { OnceLock::new() }; FAULTS.len()];

/// Installs the fault handler: a SIGSEGV (on macOS also a SIGBUS) the process sends itself, as
/// `raise(SIGSEGV)` does, returns; any other goes to the handler installed before, such as
/// Rust's stack overflow report, or takes the default action. Calling it again changes nothing.
/// Ports Scala Native's `scalanative_StackOverflowGuards_setup` signal handler, without its
/// stack guards: the VM checks its stack itself.
pub fn watch_faults() -> Result<(), String> {
    for (&sig, previous) in FAULTS.iter().zip(&PREVIOUS) {
        if previous.get().is_some() {
            continue;
        }

        // SAFETY: an all-zero `sigaction` is a valid value: no flags and an empty mask.
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction =
            on_fault as extern "C" fn(c_int, *mut siginfo_t, *mut c_void) as libc::sighandler_t;
        action.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART | libc::SA_ONSTACK;
        // SAFETY: as above, for the old action `sigaction` overwrites.
        let mut old: libc::sigaction = unsafe { std::mem::zeroed() };
        // SAFETY: `action` and `old` are initialized; the handler only reads `siginfo_t`, the
        // process id and `PREVIOUS`, or calls the handler that was installed before.
        if unsafe { libc::sigaction(sig, &action, &mut old) } != 0 {
            return Err(format!("sigaction: {}", std::io::Error::last_os_error()));
        }
        let _ = previous.set(old);
    }
    Ok(())
}

extern "C" fn on_fault(sig: c_int, info: *mut siginfo_t, context: *mut c_void) {
    // SAFETY: the kernel passes a valid `siginfo_t` to an `SA_SIGINFO` handler.
    if unsafe { is_self_sent(&*info) } {
        return;
    }

    let Some(previous) = FAULTS.iter().position(|&s| s == sig).and_then(|i| PREVIOUS[i].get()) else {
        return default_action(sig);
    };
    let handler = previous.sa_sigaction;
    if handler == libc::SIG_DFL || handler == libc::SIG_IGN || handler == libc::SIG_ERR {
        return default_action(sig);
    }
    if previous.sa_flags & libc::SA_SIGINFO != 0 {
        // SAFETY: an `SA_SIGINFO` action holds a three-argument handler, called with the
        // arguments this handler received.
        let f: extern "C" fn(c_int, *mut siginfo_t, *mut c_void) = unsafe { std::mem::transmute(handler) };
        f(sig, info, context);
    } else {
        // SAFETY: an action without `SA_SIGINFO` holds a one-argument handler.
        let f: extern "C" fn(c_int) = unsafe { std::mem::transmute(handler) };
        f(sig);
    }
}

/// Whether `info` describes a signal this process sent itself.
fn is_self_sent(info: &siginfo_t) -> bool {
    // SAFETY: `si_pid` is set for the self-sent codes checked first; `getpid` has no
    // preconditions and is async-signal-safe.
    SELF_SENT.contains(&info.si_code) && unsafe { info.si_pid() == libc::getpid() }
}

/// Restores the default action of `sig`, so the fault that returns from here ends the process.
fn default_action(sig: c_int) {
    // SAFETY: `signal` with `SIG_DFL` has no preconditions and is async-signal-safe.
    unsafe { libc::signal(sig, libc::SIG_DFL) };
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn self_sent_segv_returns() {
        super::watch_faults().unwrap();
        // SAFETY: `raise` has no preconditions; the handler returns on a self-sent SIGSEGV.
        assert_eq!(unsafe { libc::raise(libc::SIGSEGV) }, 0);
        // SAFETY: as above, a second time, after the handler ran once.
        assert_eq!(unsafe { libc::raise(libc::SIGSEGV) }, 0);
    }
}
