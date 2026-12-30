mod from_tasty;
mod sources;

use clap::Parser;
use lower::output::{Lowered, nir_with_tasty};
use lower::{Backend, Isolated, MetUniques, Options};
use macros::{Macros, VmMacros};
use std::path::PathBuf;
use syntax::source::SourceFile;
use tasty::Universe;

/// Allocates the memory of the Rust code; C code keeps the C library's `malloc` (ADR 0209).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Lowers Scala files through the Rust frontend into NIR files; several files are typed as one
/// unit, with the options of their `//> using options` directives; other directives and options
/// the frontend does not implement are refused. When it refuses a file, the refused files are
/// reported, nothing is written and the run fails. With `--cp`, they see the TASTy of those
/// directories, and macro calls run in a VM over the library and their NIR. With `--from-tasty`,
/// it lowers TASTy files of a jar instead.
///
/// Environment: SCIVOLO_LIBS holds the library jars (default: ref/libs).
#[derive(Parser)]
#[command(name = "scivolo-lower")]
struct Cli {
    /// A directory of TASTy and NIR files compiled before.
    #[arg(long)]
    cp: Vec<PathBuf>,
    /// A jar or directory whose TASTy the sources see, without its NIR.
    #[arg(long)]
    tasty: Vec<PathBuf>,
    /// Like `--tasty`, its classes standing for the JDK's: with `--javalib`, as Java classes;
    /// without, ahead of the library's, in place of javalib's classes of the same names.
    #[arg(long)]
    jdk_tasty: Vec<PathBuf>,
    /// The sources are javalib's: javalib's classes are Scala classes, not the JDK's.
    #[arg(long)]
    javalib: bool,
    /// The sources are Scala's library's: its classes are compiled in the same run.
    #[arg(long, conflicts_with = "javalib")]
    scalalib: bool,
    /// The sources see the JDK 17 API: no forwarders to javalib's methods JDK 17 lacks.
    #[arg(long, conflicts_with = "javalib")]
    jdk_17: bool,
    /// Macro calls run in a VM over the library's NIR, also without `--cp`.
    #[arg(long)]
    macros: bool,
    /// Names each source in positions by its path relative to this directory, not by its file name.
    #[arg(long)]
    sourceroot: Option<PathBuf>,
    /// Names each source in NIR positions by its path relative to the first of these directories
    /// it is under instead, as Scala Native's `positionRelativizationPaths`; TASTy keeps the path
    /// from `--sourceroot`.
    #[arg(long, requires = "sourceroot")]
    position_root: Vec<PathBuf>,
    /// A compiler option of all sources, checked as the options of their directives.
    #[arg(long = "scalac-option", allow_hyphen_values = true)]
    scalac_options: Vec<String>,
    /// Writes the NIR of the files the frontend accepts, leaving out the refused ones and the
    /// files that need them, then fails; for measurements only.
    #[arg(long)]
    leave_out_refused: bool,
    /// Also writes the TASTy of the top-level classes, `pkg/Class.tasty`; a file whose classes
    /// are not pickled keeps its NIR, why on stderr.
    #[arg(long)]
    pickle: bool,
    /// Lowers the TASTy files of the top-level names given in place of Scala files, e.g.
    /// `a.B` for `a/B.tasty`, read from this jar, as dotty's `-from-tasty` does.
    #[arg(long)]
    from_tasty: Option<PathBuf>,
    /// The Scala files.
    #[arg(required = true)]
    files: Vec<String>,
    /// The directory to write the NIR and TASTy files to, emptied first.
    out_dir: PathBuf,
}

fn main() {
    let Cli {
        cp,
        tasty,
        jdk_tasty,
        javalib,
        scalalib,
        jdk_17,
        macros,
        sourceroot,
        position_root,
        scalac_options,
        leave_out_refused,
        pickle,
        from_tasty,
        files,
        out_dir: out,
    } = Cli::parse();
    let libs = std::env::var_os("SCIVOLO_LIBS")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs"), PathBuf::from);
    let jars = [&typer::dump::library_jars(&libs)[..], &cp, &tasty].concat();
    let (all, jdk) = match javalib {
        true => ([&jars[..], &jdk_tasty].concat(), jars.len()..jars.len() + jdk_tasty.len()),
        false => ([&jdk_tasty[..], &jars].concat(), 0..jdk_tasty.len()),
    };
    let open = || {
        let mut u = Universe::open(&all).expect("opening the library");
        u.set_jdk_jars(jdk.clone());
        if javalib {
            u.set_javalib_sources();
        }
        if scalalib {
            u.set_same_run_jar(jdk.end);
        }
        if jdk_17 {
            u.set_jdk_17_view();
        }
        u
    };
    if let Some(jar) = from_tasty {
        from_tasty::write(&[&jars[..], &[jar]].concat(), &files, &out);
    }
    let sources = sources::read_all(&files, sourceroot.as_deref(), &position_root);
    let mut vm = (macros || !cp.is_empty()).then(|| {
        let nir = libs::jars().unwrap_or_else(|e| fail(&e));
        let classpath = vm::Classpath::with_jars(&cp, &nir).unwrap_or_else(|e| fail(&format!("{cp:?}: {e}")));
        vm::Vm::new(classpath).unwrap_or_else(|e| fail(&format!("the macro VM: {e}")))
    });
    let mut options: Vec<&str> = scalac_options.iter().map(String::as_str).collect();
    for s in &sources {
        options.extend(lower::driver::directives(&s.text).unwrap_or_else(|e| fail(&e)).options);
    }
    let mut checked = lower::driver::checked_options(&options).unwrap_or_else(|e| fail(&e));
    let Options { config: cfg, java_output_version, .. } = checked;
    let settings = std::mem::take(&mut checked.macros);
    let mut open = || {
        let mut u = open();
        u.set_java_release(java_output_version);
        u
    };
    let copies = || sources.iter().map(|s| SourceFile::new(s.name.clone(), s.text.clone())).collect();
    let mut runner = vm.as_mut().map(|vm| VmMacros { vm, sources: copies(), settings });
    let macros = runner.as_mut().map(|r| r as &mut dyn Macros);
    let backend = if pickle { Backend::NativeWithTasty } else { Backend::Native };
    let (lowered, refused) = match &sources[..] {
        [one] if !pickle => {
            let nir = lower::compile_with(&mut open(), one, cfg, macros);
            let lowered = |nir| Lowered { nir, tasty: Vec::new(), unpickled: Vec::new() };
            (nir.map(|(nir, diags)| (lowered(nir), diags)), Vec::new())
        }
        many => match lower::compile_isolated(
            &mut open,
            many,
            (cfg, &MetUniques::default()),
            macros,
            (backend, nir_with_tasty),
        ) {
            Ok(Isolated { out, diags, refused, typings, .. }) => {
                if leave_out_refused {
                    eprintln!("typings: {typings}");
                }
                (Ok((out, diags)), refused)
            }
            Err(e) => (Err(e), Vec::new()),
        },
    };
    let _ = std::fs::remove_dir_all(&out);
    for r in &refused {
        eprintln!("{}: {}", r.file, r.refusal.one_line());
    }
    if !refused.is_empty() && !leave_out_refused {
        std::process::exit(1);
    }
    let lowered = lowered.map(|(lowered, warnings)| (lowered, checked.shown_warnings(warnings, &copies())));
    match lowered {
        Ok((_, warnings)) if let Some(why) = checked.fatal_refusal(&warnings) => fail(why),
        Ok((lowered, _)) => {
            lowered.write(&out).unwrap_or_else(|e| fail(&format!("writing {e}")));
            lowered.nir.iter().for_each(|f| println!("{}.nir", f.name));
            lowered.unpickled.iter().for_each(|why| eprintln!("no TASTy: {why}"));
            if !refused.is_empty() {
                std::process::exit(1);
            }
        }
        Err(e) => {
            let listed = e.what.contains('\n');
            let error = e.diags.items.iter().find(|d| d.level == syntax::diag::Level::Error && !listed);
            fail(&match error {
                Some(d) => format!("{}: {}", e.what, d.message.replace('\n', " ")),
                None => e.one_line(),
            })
        }
    }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}
