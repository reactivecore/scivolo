//! `scivolo-aot`: compiles Scala sources or NIR into a native executable with Cranelift.

mod blob;
mod classes;
mod codegen;
mod entry;
mod frontend;
mod link;
mod reach;
mod resources;
mod sources;
mod tables;
mod timings;

use clap::Parser;
use libs::deps::Libraries;
use std::path::{Path, PathBuf};

pub type R<T> = Result<T, String>;

/// Compile Scala sources, or the NIR of a classpath, into a native executable.
#[derive(Parser)]
#[command(name = "scivolo-aot", version = version::VERSION)]
struct Args {
    /// Directory of `.nir` files to link, or jar whose TASTy and NIR the sources use.
    #[arg(long = "cp")]
    classpath: Vec<PathBuf>,
    /// Name of an `(Int) => Int` method the executable calls with its argument, instead of a
    /// main class.
    #[arg(long, conflicts_with = "main")]
    entry: Option<String>,
    /// Path of the executable.
    #[arg(short = 'o', required_unless_present = "out_dir")]
    output: Option<PathBuf>,
    /// Directory the NIR of the sources goes to, instead of an executable.
    #[arg(short = 'd', conflicts_with = "output")]
    out_dir: Option<PathBuf>,
    /// The object or class whose `main` the executable runs; needed when several have one.
    #[arg(long)]
    main: Option<String>,
    /// A Scala Native library from Maven, with what it depends on, fetched by scivolo-fetch:
    /// `group::artifact::version` or `group::artifact:version` (the `_native0.5_3` artifact),
    /// or `group:artifact:version` as named; repeatable.
    #[arg(long = "dep", value_name = "COORDINATE")]
    deps: Vec<String>,
    /// A Maven repository libraries come from, after Maven Central, as scivolo-fetch's
    /// `--repository` takes it; repeatable.
    #[arg(long = "repository", value_name = "URL")]
    repositories: Vec<String>,
    /// An option passed to `cc` when linking the executable, such as `-L/opt/libpq/lib`, the
    /// directory of a library a `@link` names; before those of `//> using nativeLinking`;
    /// repeatable.
    #[arg(long = "native-linking", value_name = "OPTION", allow_hyphen_values = true)]
    linking: Vec<String>,
    /// Names each source in positions by its path relative to this directory.
    #[arg(long)]
    sourceroot: Option<PathBuf>,
    /// Print the wall time of each phase to stderr.
    #[arg(long)]
    timings: bool,
    /// The number of threads functions are compiled on; the executable is the same for any
    /// number. Default: one per core.
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..))]
    threads: Option<u16>,
    /// Links the multithreaded C runtime, so that a `Thread` is an OS thread and `synchronized`
    /// locks. In progress (#596); what does not work yet:
    /// - A garbage collection while a second thread runs or waits ends the program after 60 s, as
    ///   no thread stops for the collector. Programs that allocate little are not affected.
    /// - Only the main thread throws `StackOverflowError`; exceptions of other threads have no stack
    ///   trace, and two threads that make stack traces at once may crash.
    /// - An `object` or a `lazy val` two threads use first at once, also one of the library, may be
    ///   initialized twice or seen half initialized, e.g. as a `NullPointerException`.
    /// - `@volatile` fields have no memory order, and callbacks on threads C started fail.
    #[arg(long, hide = true)]
    multithreading: bool,
    #[command(flatten)]
    quirks: lower::QuirkSwitches,
    /// `.scala` files and directories of them; without any, a main class of the classpath.
    inputs: Vec<String>,
}

/// Fails on inputs and options that do not go together: sources, main class names (`named`),
/// `--main`, `--entry` and `-d`.
fn check(args: &Args, srcs: &[String], named: &[String]) -> R<()> {
    if let Some(path) = named.iter().find(|n| n.contains('/')) {
        return Err(format!("{path}: no such directory"));
    }
    if args.out_dir.is_some() && (srcs.is_empty() || args.main.is_some() || args.entry.is_some()) {
        return Err("-d writes the NIR of sources; it takes sources and neither --main nor --entry".into());
    }
    match (srcs.is_empty(), named, &args.main, &args.entry) {
        (true, [_], Some(_), _) => Err("a main class both as an argument and with --main".into()),
        (true, [], None, None) => Err("a main class or --entry is required".into()),
        (true, [_, _, ..], _, _) => Err(format!("several main classes given: {}", named.join(" "))),
        (false, [_, ..], _, _) => {
            Err(format!("sources and a main class name mixed ({}); use --main", named.join(" ")))
        }
        _ => Ok(()),
    }
}

fn run(args: &Args) -> R<()> {
    let mut timings = timings::Timings::new();
    let (srcs, named): (Vec<String>, Vec<String>) =
        args.inputs.iter().cloned().partition(|a| sources::is_source(a));
    check(args, &srcs, &named)?;
    let quirks = args.quirks.quirks()?;
    let unit = match srcs.is_empty() {
        true => None,
        false => Some(frontend::read(&sources::collect(&srcs)?, args.sourceroot.as_deref())?),
    };
    let unit = unit.map(|mut u| {
        u.quirks = quirks;
        u
    });
    let (jars, dirs): (Vec<PathBuf>, Vec<PathBuf>) =
        args.classpath.iter().cloned().partition(|p| p.extension().is_some_and(|e| e == "jar"));
    let mut libraries = Libraries::default();
    libraries.add(&args.deps, &args.repositories, Path::new(""));
    let mut linking = args.linking.clone();
    if let Some(u) = &unit {
        libraries.add(&u.libraries.deps, &u.libraries.repositories, Path::new(""));
        linking.extend_from_slice(&u.linking);
    }
    let mut lib_jars = libs::jars()?;
    lib_jars.extend(jars);
    // Temporary until #115 (native code of dependencies): the C sources in dependency jars are
    // not compiled into the executable.
    lib_jars.extend(libs::deps::fetch(&libraries)?);
    let image = libs::image(&lib_jars).map_err(|e| format!("library image: {e}"))?;
    let mut classpath = dirs;
    let main = match (unit, &named[..], &args.main) {
        (None, [main], _) | (None, [], Some(main)) => Some(main.clone()),
        (None, _, _) => None,
        (Some(unit), _, _) => {
            if let Some(out) = &args.out_dir {
                return frontend::compile_into(&unit, image, out);
            }
            let (nir, mains) = frontend::compile(&unit, &lib_jars, image)?;
            timings.lap("frontend");
            classpath.insert(0, nir);
            match &args.entry {
                Some(_) => None,
                None => Some(sources::pick(&mains, args.main.as_deref())?),
            }
        }
    };
    let output = args.output.as_ref().ok_or("-o is required to link an executable")?;
    let classpath_entries = classpath.clone();
    let classpath = vm::Classpath::with_image(&classpath, image).map_err(|e| e.to_string())?;
    let mut world = vm::World::new(classpath);
    let (root, stub) = match (&args.entry, main) {
        (Some(entry), _) => {
            (codegen::Root::Entry(entry::find(&classpath_entries, entry, &mut world)?), "entry.c")
        }
        (None, Some(main)) => (codegen::Root::Main(world.top(&main)), "main.c"),
        (None, None) => return Err("a main class or --entry is required".into()),
    };
    timings.lap("load");
    let cores = || std::thread::available_parallelism().map_or(1, |n| n.get());
    let threads = args.threads.map_or_else(cores, usize::from);
    let options = codegen::Options { threads, multithreading: args.multithreading };
    let program = codegen::compile(&mut world, root, options, &mut timings)?;
    link::executable(&program, &linking, stub, output)?;
    timings.lap("link");
    if args.timings {
        timings.print();
    }
    Ok(())
}

fn main() {
    let args = Args::parse();
    if let Err(e) = run(&args) {
        eprintln!("scivolo-aot: {e}");
        std::process::exit(1);
    }
}
