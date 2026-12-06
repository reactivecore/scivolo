//! Runs of macro implementations and macro annotations, `host` serving their quotes.

use super::parking::Expansion;
use super::quotes::{HOST, MacroArg, QuoteHost, after};
use crate::interp::{Flow, Unwind};
use crate::layout::{ARRAY_HEADER, ARRAY_LENGTH};
use crate::{Internal, Vm, VmError, heap};
use nir::{GlobalId, StrId};
use std::cell::Cell;
use std::rc::Rc;

const ANNOTATE: &str = "D8annotateL16java.lang.ObjectiiiEO";

const INTERNAL_ERROR: &str = "java.lang.InternalError";

const ERROR: &str = "java.lang.Error";

const NO_CLASS_DEF: &str = "java.lang.NoClassDefFoundError";

/// Native stack, and frame stack, a macro expansion may use; deeper calls throw
/// `StackOverflowError`.
const EXPANSION_STACK: usize = 64 << 20;

/// The prefix of the message of the `InternalError` reporting a feature the VM, or the lowering
/// of a member from TASTy, does not support.
pub const UNSUPPORTED: &str = "scivolo: unsupported: ";

impl Vm {
    /// Calls method `sig` of module `module` with `args`, `host` serving its quotes; the number
    /// of the expression it returns. `host` is handed back whatever the outcome, also when the
    /// run parks in an implicit search (`take_parked`).
    pub fn expand_macro(
        &mut self,
        host: Box<dyn QuoteHost>,
        (module, sig): (&str, &str),
        args: &[MacroArg],
    ) -> (Box<dyn QuoteHost>, Result<u32, VmError>) {
        let module = self.world.top(module);
        let sig = StrId(self.world.pool.strings.intern(sig.into()));
        let quote_host = self.world.top(HOST);
        let id = self.world.member(quote_host, "D6exprIdL17scala.quoted.ExpriEO");
        self.expansion((host, true), args, move |vm, quote_host, values| {
            let target = vm.module(module)?;
            let f = vm.virtual_method(target, sig)?;
            let returned = vm.call(f, &[&[target as u64], values].concat())?;
            Ok(vm.call_global(id, &[quote_host, returned])? as u32)
        })
    }

    /// Calls `transform` of a new instance of macro annotation `class`, made by constructor
    /// `ctor` from `args`, on expressions `definition` and `companion` (`-1` for none) through
    /// `QuoteHost.annotate`, `host` serving its quotes. `host` is handed back whatever the outcome.
    pub fn expand_annotation(
        &mut self,
        host: Box<dyn QuoteHost>,
        (class, ctor): (&str, &str),
        args: &[MacroArg],
        (definition, companion): (u32, i32),
    ) -> (Box<dyn QuoteHost>, Result<u32, VmError>) {
        let class = self.world.top(class);
        let ctor = self.world.member(class, ctor);
        let quote_host = self.world.top(HOST);
        let annotate = self.world.member(quote_host, ANNOTATE);
        self.expansion((host, false), args, move |vm, quote_host, values| {
            let cls = vm.link(class)?;
            let annotation = vm.alloc_object(cls) as u64;
            vm.call_global(ctor, &[&[annotation], values].concat())?;
            let made = [quote_host, annotation, definition as u64, companion as u32 as u64];
            let n = vm.call_global(annotate, &made)?;
            std::hint::black_box(annotation);
            Ok(n as u32)
        })
    }

    /// What `call` answers on the `QuoteHost` module and the values of `args` in a run of the main
    /// thread, `host` serving its quotes; with `can_park` the run may park in an implicit search.
    fn expansion(
        &mut self,
        (host, can_park): (Box<dyn QuoteHost>, bool),
        args: &[MacroArg],
        call: impl FnOnce(&mut Vm, u64, &[u64]) -> Flow<u32> + 'static,
    ) -> (Box<dyn QuoteHost>, Result<u32, VmError>) {
        let unboxed: Vec<Option<u64>> = std::iter::successors(Some(0), |&i| Some(after(args, i)))
            .take_while(|&i| i < args.len())
            .map(|i| match args[i] {
                MacroArg::Unboxed(bits) => Some(bits),
                _ => None,
            })
            .collect();
        self.quotes.count += 1;
        let out = Rc::new(Cell::new(0));
        let result = out.clone();
        let (number, args) = (self.quotes.count, args.to_vec());
        self.quotes.current = Expansion { args, number, result: out.clone(), can_park, ..Default::default() };
        self.quotes.host = Some(host);
        let quote_host = self.world.top(HOST);
        let made_args = self.world.member(quote_host, "D4argsLAL16java.lang.Object_EO");
        let run = self.run_main_thread(move |vm| {
            vm.limit_stack(EXPANSION_STACK);
            let host = vm.module(quote_host)? as u64;
            let arr = vm.call_global(made_args, &[host])? as usize;
            let len: i32 = heap::read(arr + ARRAY_LENGTH);
            let at = |i: usize| match unboxed.get(i) {
                Some(&Some(bits)) => bits,
                _ => heap::read::<u64>(arr + ARRAY_HEADER as usize + 8 * i),
            };
            let values: Vec<u64> = (0..len as usize).map(at).collect();
            result.set(call(vm, host, &values)?);
            std::hint::black_box(arr);
            Ok(())
        });
        let host = self.quotes.host.take().expect("the quote host of the macro expansion");
        (host, run.map(|()| out.get()))
    }

    /// Switches on the quirks `quirks` for the macro expansions to come, off the others.
    pub fn set_quirks(&mut self, quirks: crate::Quirks) {
        self.quotes.quirks = quirks;
    }

    /// How many macro expansions ran.
    pub fn macro_expansions(&self) -> u32 {
        self.quotes.count
    }

    /// Records, while a macro expansion runs, the unsupported feature throwable `exc` reports:
    /// an `InternalError` whose message starts with `UNSUPPORTED`, as the VM and the stub of a
    /// member not read from TASTy throw; a handler catching it then does not hide it.
    pub fn note_thrown(&mut self, exc: usize) {
        if self.quotes.host.is_none() || self.class_name(self.class_of(exc)) != INTERNAL_ERROR {
            return;
        }
        let message = self.string_getter(exc, "getMessage");
        if let Some(what) = message.as_deref().and_then(|m| m.strip_prefix(UNSUPPORTED)) {
            self.note_unsupported(what);
        }
        std::hint::black_box(exc);
    }

    /// Records, while a macro expansion runs, unsupported feature `what`; the first one counts.
    pub fn note_unsupported(&mut self, what: &str) {
        if self.quotes.host.is_some() {
            self.quotes.current.unsupported.get_or_insert_with(|| what.to_owned());
        }
    }

    /// Takes the first unsupported feature the last macro expansion met, caught or not.
    pub fn take_unsupported(&mut self) -> Option<String> {
        self.quotes.current.unsupported.take()
    }

    /// Takes the modules whose construction failed in the last macro expansion.
    pub fn take_failed_modules(&mut self) -> FailedModules {
        FailedModules(std::mem::take(&mut self.quotes.current.failed_modules))
    }

    /// Forgets the instances of modules `failed`: each is constructed again on its next access,
    /// as when the expansion that failed them runs again (ADR 0149).
    pub fn forget_modules(&mut self, failed: FailedModules) {
        for name in failed.0 {
            self.modules.remove(&name);
            self.quotes.uninitialized.remove(&name);
        }
    }

    /// Records module `name`, whose construction in a macro expansion unwound with `u`, as a JVM
    /// class whose static initializer threw: an `Error` is thrown unchanged, another exception
    /// as the cause of an `ExceptionInInitializerError`; later accesses throw
    /// `NoClassDefFoundError` until `forget_modules`. A fatal VM error, or an unsupported feature
    /// met in the construction (none `noted` before it), unwinds unchanged and the module is
    /// constructed again on its next access.
    pub fn module_failed(&mut self, name: GlobalId, u: Unwind, noted: bool) -> Unwind {
        let Some(exc) = u.thrown().filter(|_| noted || self.quotes.current.unsupported.is_none()) else {
            self.modules.remove(&name);
            return u;
        };
        self.quotes.current.failed_modules.push(name);
        self.quotes.uninitialized.insert(name);
        let error = match self.link_top(ERROR) {
            Ok(error) => error,
            Err(e) => return e.into(),
        };
        if self.is_subclass(self.class_of(exc), error) {
            return u;
        }
        self.throw_initializer_error(exc).err().unwrap_or(u)
    }

    /// Throws the `NoClassDefFoundError` a JVM throws on accessing module `name`, whose
    /// construction failed in a macro expansion.
    pub fn uninitialized_module(&mut self, name: GlobalId) -> Flow<usize> {
        let message = format!("Could not initialize class {}", self.world.pool.top_name(name));
        self.throw_new_with(NO_CLASS_DEF, &message)?;
        Err(VmError::Internal(Internal::Returned("throwing NoClassDefFoundError".into())).into())
    }
}

/// Modules whose construction failed in a macro expansion.
pub struct FailedModules(Vec<GlobalId>);
