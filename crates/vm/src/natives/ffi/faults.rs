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
/// `raise(SIGSEGV)` on Linux does, returns; any other goes to the handler installed before,
/// Rust's stack overflow report, and if that returns, ends the process with status `sig` after
/// Scala Native's `Unhandled signal` line. Calling it again changes nothing.
/// Ports Scala Native's `scalanative_StackOverflowGuards_setup` signal handler, without its
/// stack guards and stack trace: the VM checks its stack itself.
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
        // SAFETY: `action` and `old` are initialized; the handler reads `siginfo_t`, the process
        // id and `PREVIOUS`, calls the handler installed before, `write` and `_exit`, all
        // async-signal-safe and without allocation.
        if unsafe { libc::sigaction(sig, &action, &mut old) } != 0 {
            return Err(format!("sigaction: {}", std::io::Error::last_os_error()));
        }
        let _ = previous.set(old);
    }
    Ok(())
}

extern "C" fn on_fault(sig: c_int, info: *mut siginfo_t, context: *mut c_void) {
    // SAFETY: the kernel passes a valid `siginfo_t` to an `SA_SIGINFO` handler.
    let info_ref = unsafe { &*info };
    if is_self_sent(info_ref) {
        return;
    }

    if let Some(previous) = FAULTS.iter().position(|&s| s == sig).and_then(|i| PREVIOUS[i].get()) {
        call_previous(previous, sig, info, context);
    }
    unhandled(sig, info_ref);
}

/// Whether `info` describes a signal this process sent itself.
fn is_self_sent(info: &siginfo_t) -> bool {
    // SAFETY: `si_pid` is set for the self-sent codes checked first; `getpid` has no
    // preconditions and is async-signal-safe.
    SELF_SENT.contains(&info.si_code) && unsafe { info.si_pid() == libc::getpid() }
}

/// Calls `previous`'s handler, unless it is the default, ignore or error action or this handler.
fn call_previous(previous: &libc::sigaction, sig: c_int, info: *mut siginfo_t, context: *mut c_void) {
    let handler = previous.sa_sigaction;
    let own = on_fault as extern "C" fn(c_int, *mut siginfo_t, *mut c_void) as libc::sighandler_t;
    if [libc::SIG_DFL, libc::SIG_IGN, libc::SIG_ERR, own].contains(&handler) {
        return;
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

/// Writes `ScalaNative: Unhandled signal N, si_addr=P` to stderr, as Scala Native's `fprintf`
/// does, and ends the process with status `sig`, without a stack trace.
fn unhandled(sig: c_int, info: &siginfo_t) -> ! {
    let mut line = Line::default();
    line.push(b"ScalaNative: Unhandled signal ");
    line.push_digits(sig as u64, 10);
    line.push(b", si_addr=");
    // SAFETY: `si_addr` reads plain bytes of the `siginfo_t`, meaningful for a fault or not.
    let addr = unsafe { info.si_addr() } as u64;
    if addr == 0 && cfg!(target_os = "linux") {
        line.push(b"(nil)");
    } else {
        line.push(b"0x");
        line.push_digits(addr, 16);
    }
    line.push(b"\n");
    // SAFETY: `write` and `_exit` are async-signal-safe; `line` outlives the call.
    unsafe {
        libc::write(libc::STDERR_FILENO, line.bytes.as_ptr().cast(), line.len);
        libc::_exit(sig)
    }
}

/// The longest line `unhandled` writes.
const LINE_CAPACITY: usize = 96;

/// A line of at most `LINE_CAPACITY` bytes on the stack.
struct Line {
    bytes: [u8; LINE_CAPACITY],
    len: usize,
}

impl Default for Line {
    fn default() -> Self {
        Line { bytes: [0; LINE_CAPACITY], len: 0 }
    }
}

impl Line {
    fn push(&mut self, text: &[u8]) {
        let n = text.len().min(LINE_CAPACITY - self.len);
        self.bytes[self.len..self.len + n].copy_from_slice(&text[..n]);
        self.len += n;
    }

    fn push_digits(&mut self, mut n: u64, radix: u64) {
        let mut digits = [0u8; 64];
        let mut start = digits.len();
        loop {
            start -= 1;
            digits[start] = b"0123456789abcdef"[(n % radix) as usize];
            n /= radix;
            if n == 0 {
                break;
            }
        }
        self.push(&digits[start..]);
    }
}

#[cfg(test)]
mod tests {
    /// How long the child waits for the signal.
    const WAIT_SECONDS: u32 = 10;

    #[test]
    fn segv_from_another_process_ends_with_status_11() {
        super::watch_faults().unwrap();
        let mut pipe = [0; 2];
        // SAFETY: `pipe` has room for the two descriptors.
        assert_eq!(unsafe { libc::pipe(pipe.as_mut_ptr()) }, 0);

        // SAFETY: the child calls only async-signal-safe functions until it ends.
        let child = unsafe { libc::fork() };
        assert!(child >= 0);
        if child == 0 {
            // SAFETY: async-signal-safe calls on the pipe this process owns.
            unsafe {
                libc::write(pipe[1], b"r".as_ptr().cast(), 1);
                libc::sleep(WAIT_SECONDS);
                libc::_exit(0)
            }
        }

        let mut ready = 0u8;
        let mut status = 0;
        // SAFETY: `ready` and `status` are valid for writes; `child` is this process's child.
        unsafe {
            assert_eq!(libc::read(pipe[0], (&raw mut ready).cast(), 1), 1);
            assert_eq!(libc::kill(child, libc::SIGSEGV), 0);
            assert_eq!(libc::waitpid(child, &mut status, 0), child);
            libc::close(pipe[0]);
            libc::close(pipe[1]);
        }
        assert!(libc::WIFEXITED(status), "status {status:#x}");
        assert_eq!(libc::WEXITSTATUS(status), libc::SIGSEGV);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn self_sent_segv_returns() {
        super::watch_faults().unwrap();
        // SAFETY: `raise` has no preconditions; the handler returns on a self-sent SIGSEGV.
        assert_eq!(unsafe { libc::raise(libc::SIGSEGV) }, 0);
        // SAFETY: as above, a second time, after the handler ran once.
        assert_eq!(unsafe { libc::raise(libc::SIGSEGV) }, 0);
    }
}
