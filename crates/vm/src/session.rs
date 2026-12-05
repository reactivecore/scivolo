//! Running Scala code: a whole program, or a session whose runtime lives across many runs, with
//! NIR added between them.

use crate::interp::{self, Flow};
use crate::{Vm, VmError};
use std::cell::Cell;
use std::rc::Rc;

const RUNTIME: &str = "scala.scalanative.runtime.package$";
const SHOW: &str = "scivolo.repl.Show$";

impl Vm {
    /// Runs `main(args)` of the top-level object or class `entry` on the main green thread as a
    /// Scala Native executable does: runtime initialization, the program's static initializers,
    /// `main`, then the runtime's shutdown, which runs queued tasks. Interpreted calls throw
    /// `StackOverflowError` within `STACK_RESERVE` of the end of their thread's stack. Refuses
    /// a program whose static calls name a missing member after runtime initialization
    /// (`check_static_calls`).
    pub fn run_main(&mut self, entry: &str, args: &[String]) -> Result<(), VmError> {
        let init = self.initializer(entry, args);
        let entry = entry.to_owned();
        self.run_training(move |vm| {
            let args = init(vm)?;
            vm.check_static_calls(&entry)?;
            vm.run_program_initializers()?;
            let top = vm.world.top(&entry);
            let main = vm.world.member(top, crate::static_calls::MAIN_SIG);
            vm.call_global(main, &[args])?;
            vm.shutdown_runtime()
        })
    }

    /// Initializes the runtime for program `program` with arguments `args`.
    pub fn start_runtime(&mut self, program: &str, args: &[String]) -> Result<(), VmError> {
        let init = self.initializer(program, args);
        self.run_training(move |vm| init(vm).map(drop))
    }

    /// What initializes the runtime for `program` with `args` on the main thread, returning
    /// the arguments array: `init`, or in a restored VM the effects of `init` that depend on the
    /// process.
    fn initializer(&mut self, program: &str, args: &[String]) -> impl FnOnce(&mut Vm) -> Flow + 'static {
        let restored = self.restored.map(|info| (info, program.to_owned(), args.to_vec()));
        let argv = if restored.is_none() { self.c_argv(program, args) } else { 0 };
        let argc = args.len() + 1;
        move |vm: &mut Vm| {
            let args = match restored {
                Some((info, program, args)) => vm.start_restored(info, &program, &args)?,
                None => vm.init_runtime(argc, argv)?,
            };
            if let Some(path) = vm.snapshot_to.take()
                && let Err(e) = vm.save_snapshot(&path)
                && vm.funcs.trace
            {
                eprintln!("no snapshot: {e}");
            }
            Ok(args)
        }
    }

    /// Adds NIR file `data` defining top-level `top`, which must not have been looked up yet.
    pub fn add_nir(&mut self, top: &str, data: Vec<u8>) -> Result<(), VmError> {
        Ok(self.world.add_file(top, data)?)
    }

    /// Constructs module `name` unless it was constructed before, also unsuccessfully.
    pub fn eval_module(&mut self, name: &str) -> Result<(), VmError> {
        let top = self.world.top(name);
        self.run_main_thread(move |vm| {
            #[cfg(portable)]
            vm.heap.unpin();
            let constructed = vm.module(top).map(drop);
            #[cfg(portable)]
            vm.heap.pin();
            constructed
        })
    }

    /// What the no-argument method `method` of module `module`, returning a `java.lang.String`,
    /// returns.
    pub fn call_string(&mut self, module: &str, method: &str) -> Result<String, VmError> {
        let top = self.world.top(module);
        let mut sig = String::from("D");
        nir::sig::ident(&mut sig, method);
        sig.push_str("L16java.lang.StringEO");
        let f = self.world.member(top, &sig);
        let out = Rc::new(Cell::new(String::new()));
        let result = out.clone();
        self.run_main_thread(move |vm| {
            let obj = vm.module(top)? as u64;
            let s = vm.call_global(f, &[obj])?;
            result.set(vm.read_string(s as usize)?);
            Ok(())
        })?;
        Ok(out.take())
    }

    /// What the no-argument method `method` of module `module`, returning a `java.lang.Object`,
    /// returns, as the REPL prints it: `scivolo.repl.Show(value, width, height, offset)`.
    pub fn show_value(
        &mut self,
        module: &str,
        method: &str,
        [width, height, offset]: [i32; 3],
    ) -> Result<String, VmError> {
        let top = self.world.top(module);
        let mut sig = String::from("D");
        nir::sig::ident(&mut sig, method);
        sig.push_str("L16java.lang.ObjectEO");
        let f = self.world.member(top, &sig);
        let show = self.world.top(SHOW);
        let apply = self.world.member(show, "D5applyL16java.lang.ObjectiiiL16java.lang.StringEO");
        let out = Rc::new(Cell::new(String::new()));
        let result = out.clone();
        self.run_main_thread(move |vm| {
            let show = vm.module(show)? as u64;
            let obj = vm.module(top)? as u64;
            let value = vm.call_global(f, &[obj])?;
            let s = vm.call_global(apply, &[show, value, width as u64, height as u64, offset as u64])?;
            result.set(vm.read_string(s as usize)?);
            Ok(())
        })?;
        Ok(out.take())
    }

    /// Shuts the runtime down, which runs queued tasks.
    pub fn shutdown(&mut self) -> Result<(), VmError> {
        self.run_main_thread(|vm| vm.shutdown_runtime())
    }

    /// Runs `body` on a new main green thread until it ends; an exception it does not catch is
    /// `VmError::Uncaught`.
    pub fn run_main_thread(
        &mut self,
        body: impl FnOnce(&mut Vm) -> Flow<()> + 'static,
    ) -> Result<(), VmError> {
        self.heap.end_training(false);
        self.run_training(body)
    }

    /// Runs `body` as `run_main_thread` does, in training until `init_runtime` returns. In
    /// portable mode it collects first if due, and `body` runs with the heap pinned.
    fn run_training(&mut self, body: impl FnOnce(&mut Vm) -> Flow<()> + 'static) -> Result<(), VmError> {
        #[cfg(portable)]
        {
            self.heap.collect_if_due();
            self.heap.pin();
        }
        let ran = self.run_pinned(body);
        #[cfg(portable)]
        self.heap.unpin();
        ran
    }

    /// Resumes main thread `main`, parked by `park_main_thread`, until it ends or parks again, as
    /// `run_main_thread` runs a new one.
    pub fn resume_main_thread(&mut self, main: crate::threads::ThreadId) -> Result<(), VmError> {
        self.entered(|vm| vm.resume_threads(main))
    }

    fn run_pinned(&mut self, body: impl FnOnce(&mut Vm) -> Flow<()> + 'static) -> Result<(), VmError> {
        let main = move |vm: &mut Vm| {
            body(vm).map_err(|u| match u.thrown() {
                Some(exc) => VmError::Uncaught(Box::new(vm.thrown(exc))).into(),
                None => u,
            })
        };
        self.entered(|vm| vm.run_threads(main))
    }

    /// Runs `run` of the main thread with the VM open to callbacks; an exception it throws is
    /// `VmError::Uncaught`.
    fn entered(&mut self, run: impl FnOnce(&mut Vm) -> Flow<()>) -> Result<(), VmError> {
        let vm: *mut Vm = self;
        let _running = self.callbacks.enter(vm);
        run(self).map_err(|u| match u.into_inner() {
            interp::Unwound::Throw(exc) => VmError::Uncaught(Box::new(self.thrown(exc))),
            interp::Unwound::Fatal(e) => e,
        })
    }

    /// The program's arguments array after initializing the runtime with C `argc` and `argv`.
    fn init_runtime(&mut self, argc: usize, argv: usize) -> Flow {
        let runtime = self.world.top(RUNTIME);
        let init = self.world.member(runtime, "D4initiR_LAL16java.lang.String_EO");
        let args = self
            .module(runtime)
            .and_then(|module| self.call_global(init, &[module as u64, argc as u64, argv as u64]));
        self.heap.end_training(args.is_ok());
        args
    }

    fn shutdown_runtime(&mut self) -> Flow<()> {
        let runtime = self.world.top(RUNTIME);
        let module = self.module(runtime)? as u64;
        let shutdown = self.world.member(runtime, "D10onShutdownuEO");
        self.call_global(shutdown, &[module]).map(drop)
    }
}
