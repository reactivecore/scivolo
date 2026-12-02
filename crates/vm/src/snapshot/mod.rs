//! What a heap snapshot of the trained region holds, and whether one may be taken; see ADR 0034.

mod format;
mod names;
mod read;
mod start;
mod walk;
mod write;

pub use format::parse;
pub use start::{ExecInfo, INIT_PORTED_FROM};

use crate::Vm;
use nir::GlobalId;

/// How a VM starts: cold, from a snapshot file's contents, or cold writing one to the path
/// once `run_main` or `start_runtime` has initialized the runtime. A refused restore with a
/// path to replace removes a corrupt file there and writes a fresh one.
pub enum Snapshot {
    Cold,
    Restore(Vec<u8>, Option<std::path::PathBuf>),
    Write(std::path::PathBuf),
}

/// Modules, and classes of instances, whose state depends on the process environment.
const DENIED: [&str; 14] = [
    "java.lang.SystemProperties$",
    "java.lang.EnvVars$",
    "java.lang.Runtime$",
    "java.lang.ProcessBuilder",
    "java.util.Locale$",
    "java.util.TimeZone$",
    "java.util.Random",
    "java.util.concurrent.ThreadLocalRandom$",
    "java.util.concurrent.ForkJoinPool$",
    "java.net.InetAddress$",
    "java.io.File$",
    "scala.util.Random$",
    "scala.scalanative.runtime.StackTrace$",
    "scala.scalanative.runtime.ThreadStackSize$",
];

/// Modules of `DENIED` that Scala Native 0.5.13's `init` constructs only for reads whose
/// results do not depend on the environment: `ClassTag`'s cache switch, a system property no
/// environment variable sets, and the stack trace of the out-of-memory fallback, which `init`
/// clears. They are left out of the snapshot and constructed again on first use.
const RECONSTRUCTED: [&str; 3] =
    ["java.lang.SystemProperties$", "java.lang.EnvVars$", "scala.scalanative.runtime.StackTrace$"];

/// A word the restoring process rewrites to the address of what it names.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// The C trampoline of the function, top-level name and member signature.
    Trampoline(String, String),
    /// The VM's reference to the function.
    Function(String, String),
    /// A C symbol.
    Symbol(String),
}

/// The trained region: its offsets that hold a `Target`, and how many objects it holds.
#[derive(Debug, Default)]
pub struct Walk {
    pub bytes: usize,
    pub objects: usize,
    pub targets: Vec<(usize, Target)>,
}

impl Vm {
    /// The constructed modules the snapshot keeps: all but those of `RECONSTRUCTED`.
    pub fn snapshot_modules(&self) -> impl Iterator<Item = (GlobalId, usize)> + '_ {
        let pool = &self.world.pool;
        (self.modules.iter())
            .filter(|(g, _)| !RECONSTRUCTED.contains(&pool.top_name(**g)))
            .map(|(&g, &a)| (g, a))
    }

    /// The addresses of globals the snapshot keeps: all but the C variables outside the
    /// region, such as `environ`, which the restoring process looks up again.
    pub fn snapshot_globals(&self) -> impl Iterator<Item = (GlobalId, usize)> + '_ {
        let pool = &self.world.pool;
        let in_region = |a: &usize| self.heap.trained().is_some_and(|t| t.range.contains(a));
        let c_variable = |g: GlobalId| pool.member_sig(g).and_then(nir::demangle::extern_name).is_some();
        (self.funcs.globals.iter())
            .filter(move |(g, a)| in_region(a) || !c_variable(**g))
            .map(|(&g, &a)| (g, a))
    }

    /// The walk of the region the runtime's initialization filled, or why it cannot be a
    /// snapshot.
    pub fn snapshot_walk(&self) -> Result<Walk, String> {
        let trained = self.heap.trained().ok_or("no initialization ran in the region")?;
        let pool = &self.world.pool;
        let constructed: Vec<&str> = self.snapshot_modules().map(|(g, _)| pool.top_name(g)).collect();
        if let Some(m) = DENIED.iter().find(|m| constructed.contains(m)) {
            return Err(format!("module {m} depends on the environment"));
        }
        if !self.threads.initializing.is_empty() || !self.threads.monitors.is_empty() {
            return Err("a module initializer or monitor is still held".into());
        }
        if !self.funcs.consts.is_empty() {
            return Err("constant data is keyed by this process's definitions".into());
        }
        let props = self.linktime.props.values().map(|&v| v as usize).filter(|v| trained.range.contains(v));
        let roots: Vec<usize> =
            (self.snapshot_modules().map(|(_, a)| a).chain(self.strings.values().copied()))
                .chain(self.classes.all.iter().map(|c| c.rtti))
                .chain(self.snapshot_globals().map(|(_, a)| a))
                .chain(props)
                .chain([self.thread])
                .collect();
        walk::walk(self, trained, &roots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classpath::Classpath;
    use crate::classpath::tests::library_jars;

    /// The names of `DENIED` that only other libraries than Scala Native's define.
    const FOREIGN: [&str; 2] = ["java.util.Locale$", "java.util.TimeZone$"];

    #[test]
    fn denied_modules_are_in_the_library() {
        let Some(jars) = library_jars() else { return };
        let mut library = Classpath::open(&jars).unwrap();
        for top in DENIED {
            assert_eq!(library.find(top).is_none(), FOREIGN.contains(&top), "{top}");
        }
        for top in RECONSTRUCTED {
            assert!(DENIED.contains(&top), "RECONSTRUCTED: {top} is not in DENIED");
        }
    }
}
